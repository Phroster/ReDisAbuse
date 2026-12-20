"""Bake a stereo machine room and a few dry mechanical contacts with short room tails."""
from pathlib import Path
import wave
import numpy as np

out = Path(__file__).parent / "Sounds"
out.mkdir(exist_ok=True)
rate = 24000
rng = np.random.default_rng(781)


def save(name, data):
    assert np.abs(data).max() < 1
    with wave.open(str(out / (name + ".wav")), "wb") as f:
        f.setparams((1 if data.ndim == 1 else data.shape[1], 2, rate, 0, "NONE", "NONE"))
        f.writeframes((data * 32767).astype("<i2").tobytes())


def band(t, centre, width):
    # A periodic noise band. Narrow bands give the fan its uneven mechanical whine.
    hz = np.fft.rfftfreq(len(t), 1 / rate)
    spectrum = np.fft.rfft(rng.normal(size=len(t)))
    spectrum *= np.exp(-0.5 * ((hz - centre) / width) ** 2)
    spectrum[0] = 0
    samples = np.fft.irfft(spectrum, len(t))
    return samples / samples.std()


def normalise(samples, peak):
    return samples * (peak / np.abs(samples).max())


def room(samples, amount):
    # Early concrete reflections followed by a diffuse, increasingly muffled tail.
    t = np.arange(len(samples)) / rate
    ir = (band(t, 800, 710) * np.exp(-8*t) + band(t, 2800, 900) * np.exp(-17*t))
    ir[t < 0.042] = 0
    ir /= np.linalg.norm(ir)
    ir[[383, 706, 999, 1530]] += [0.58, -0.44, 0.33, -0.24]
    n = 2 * len(t)
    wet = np.fft.irfft(np.fft.rfft(samples, n) * np.fft.rfft(ir, n))[:len(t)]
    result = samples + amount * wet * np.linalg.norm(samples) / np.linalg.norm(wet)
    result[-480:] *= np.linspace(1, 0, 480)
    return result


def contact(t, delay, centre, width, decay):
    age = np.maximum(t-delay, 0)
    return band(t, centre, width) * (1 - np.exp(-950*age)) * np.exp(-age/decay)


def steel(t, frequencies, decay):
    # Each plate has several inharmonic modes excited by the same impact.
    result = np.zeros_like(t)
    for i, hz in enumerate(frequencies):
        result += np.sin(2*np.pi*hz*t) * np.exp(-t*(1 + i*0.25)/decay) / (1 + i*0.6)
    return result * (1 - np.exp(-850*t))


def machine_room():
    t = np.arange(24 * rate) / rate
    phase = 2*np.pi*t
    motor = (0.36*np.sin(50*phase) + 0.18*np.sin(100*phase + 0.4*np.sin(phase/6))
             + 0.08*np.sin(200*phase)) * (1 + 0.14*np.sin(phase/8))
    motor += 0.62*band(t, 86, 22) + 0.22*band(t, 149, 5)
    fan = 0.34*band(t, 245, 115) + 0.08*band(t, 735, 14)
    motor += fan * (1 + 0.22*np.cos(phase/12) + 0.08*np.cos(phase*5))
    channels = []
    for side in [-1, 1]:
        air = 0.26*band(t, 405, 168) + 0.11*band(t, 1260, 530) + 0.04*band(t, 2800, 960)
        channels.append(motor + air * (1 + 0.26*np.sin(phase/8 + side)))
    bed = np.column_stack(channels)
    bed *= 0.064 / bed.std()

    # Distant pipe knocks and a valve letting off pressure, independent of the player.
    u = np.arange(2*rate) / rate
    for at, pan, level, pitch in [(1.94, .78, .14, 1), (2.17, .78, .065, .97),
                                  (8.3, .21, .12, .61), (15.7, .65, .10, 1.45),
                                  (20.4, .31, .095, .74)]:
        knock = steel(u, np.array([381, 813, 1219, 2210])*pitch, .21)
        knock += 0.6*contact(u, 0, 640, 350, .028)
        start = round(at*rate)
        for ch, weight in enumerate([1-pan, pan]):
            bed[start:start+len(u), ch] += normalise(room(knock, 2.3), level*np.sqrt(weight))
    for at, pan in [(4.8, .23), (17.8, .81)]:
        hiss = (band(u, 1720, 760) + .4*band(u, 3700, 1200)) * (1-np.exp(-22*u))*np.exp(-2.3*u)
        start = round(at*rate)
        bed[start:start+len(u)] += normalise(hiss, .105)[:, None] * np.sqrt([1-pan, pan])

    # The motor, fan and noise bands all repeat on this exact 24-second boundary.
    # Leave the seam intact. The mixer fades in only when playback starts.
    save("turbine", bed)


def ventilation_fan():
    # Periodic noise and whole cycles keep the seam quiet at every playback speed.
    global rng
    rng = np.random.default_rng(2053)
    t = np.arange(6 * rate) / rate
    phase = 2*np.pi*t
    spindle = 113*phase + .17*np.sin(phase*2/3) + .06*np.sin(phase*3)
    bearing = .32*np.sin(spindle) + .14*np.sin(2*spindle + .3) + .09*np.sin(4*spindle)
    motor = .55*band(t, 154, 35) + .28*band(t, 335, 12) + .16*band(t, 674, 22)
    air = .32*band(t, 510, 230) + .12*band(t, 1320, 560) + .045*band(t, 2650, 780)
    save("fan", normalise(bearing + motor + air * (1 + .12*np.sin(phase*7)), .78))


def footsteps():
    t = np.arange(rate//2) / rate
    for surface in ("concrete", "grate"):
        for variant in range(3):
            toe = rng.uniform(.026, .051)
            step = contact(t, 0, 112, 47, .032) + .52*contact(t, toe, 193, 76, .023)
            step += .32*contact(t, .002, 560, 248, .018)
            if surface == "grate":
                step += .24*steel(t, [327, 572, 854, 1521], .068)
                step += .54*contact(t, .004, 646, 275, .035)
                step += .37*contact(t, toe, 1620, 780, .031)
            else:
                step += .15*contact(t, toe, 1090, 630, .032)
            save(surface + str(variant), normalise(room(step, .28), .74))


def effects():
    t = np.arange(rate) / rate
    latch = contact(t, 0, 1360, 670, .012) + 1.4*contact(t, .063, 315, 153, .029)
    latch += .48*contact(t, .066, 2140, 970, .015) + .47*steel(t, [682, 1227, 2104], .045)
    save("relay", normalise(room(latch, .43), .62))

    hit = contact(t, 0, 126, 65, .078) + .8*contact(t, .012, 386, 172, .052)
    hit += .69*steel(t, [163, 318, 746, 1961], .105) + .52*contact(t, 0, 1870, 1100, .037)
    save("impact", normalise(room(hit, .46), .90))

    # Preserve the seeded noise sequence for the effects after the old plasma shot.
    rng.normal(size=5 * rate)


def armour():
    t = np.arange(rate) / rate
    # A short, low impact followed by a pair of shearing metal contacts.
    split = 1.55*contact(t, 0, 102, 56, .093) + contact(t, .014, 460, 251, .045)
    split += .55*steel(t, [178, 385, 743, 1641], .18)
    for delay in [.008, .043]:
        split += .85*contact(t, delay, 2060, 1100, .023)
    save("fracture", normalise(room(split, .55), .89))

    # A loose electrical connection sputtering out.
    arc = np.zeros_like(t)
    for delay in [0, .016, .028, .068, .121, .163, .245, .266]:
        arc += contact(t, delay, 3040, 1860, .012) * rng.uniform(.45, 1)
    arc += .31*band(t, 182, 8) * np.exp(-8*t)
    save("short", normalise(room(arc, .48), .67))
    flare = (band(t, 186, 93) + .42*band(t, 890, 600)) * (1-np.exp(-28*t))*np.exp(-5*t)
    save("flare", normalise(room(flare, .52), .76))

    for i, hz in enumerate([340, 490, 605]):
        clink = steel(t, hz*np.array([1, 1.69, 3.03, 4.88]), .11)
        clink += .62*contact(t, 0, hz, hz*.7, .022) + .45*contact(t, .061, 1670, 770, .013)
        save("clatter" + str(i), normalise(room(clink, .44), .75))


def ant_landings():
    t = np.arange(rate//2) / rate
    for variant in range(5):
        # A padded impact. The body compresses just after the forelegs touch down.
        weight = rng.uniform(.88, 1.12)
        delay = rng.uniform(.021, .036)
        thump = contact(t, 0, 174*weight, 93, .035) + 1.08*contact(t, delay, 88*weight, 38, .048)
        thump += .48*contact(t, .004, 425, 153, .021)

        # Several short, damp contacts merge into a squelch, then the claws drag.
        for at in sorted(rng.uniform(.012, .108, 10)):
            pitch = rng.uniform(580, 1450) * (1.25 - 6*at)
            thump += rng.uniform(.21, .36)*contact(t, at, pitch, pitch*.35, .009)
        scrape = contact(t, delay+.013, 1860, 980, .062)
        grain = np.clip(.52 + .35*band(t, 76, 51), 0, 1)
        thump += .62*scrape*grain
        for at in rng.uniform(.066, .171, 4):
            thump += .22*contact(t, at, rng.uniform(1450, 3250), 810, .007)
            thump += .19*contact(t, at+.002, 626, 256, .009)
        for at in rng.uniform(.055, .126, 4):
            age = np.maximum(t-at, 0)
            pitch = rng.uniform(370, 750)
            thump += .33*np.sin(2*np.pi*pitch*age*(1 + 9*age))*np.exp(-age/.008)

        save("antland" + str(variant), normalise(room(np.tanh(.38*thump), .28), .67))


def breaking_wall():
    t = np.arange(rate*3//4) / rate
    for variant in range(4):
        # A brittle split over a hollow thud, then small chips striking the floor.
        crack = contact(t, 0, 128, 81, .068) + .75*contact(t, .008, 490, 260, .035)
        for delay in rng.uniform(0, .075, 6):
            crack += .69*contact(t, delay, rng.uniform(1300, 3100), 1100, .011)
        for delay in rng.uniform(.085, .48, 20):
            crack += (.55-delay)*contact(t, delay, rng.uniform(700, 3600), 575, .012)
        save("crack" + str(variant), normalise(room(np.tanh(.55*crack), .36), .74))


def health_pickup():
    # A soft latch, then two overlapping resonances with a short room tail.
    t = np.arange(rate*3//5) / rate
    sound = .27*contact(t, 0, 1150, 680, .018) + .36*contact(t, .012, 205, 85, .034)
    for at, hz in [(0, 440), (.074, 660)]:
        age = np.maximum(t - at, 0)
        tone = np.sin(2*np.pi*hz*age) + .16*np.sin(2*np.pi*hz*2.01*age)
        sound += tone*(1 - np.exp(-age*125))*np.exp(-age*12)
    save("health", normalise(room(sound, .23), .63))


def ammo_pickup():
    # A short metal slide, then the spring catch snapping shut.
    t = np.arange(rate*2//5) / rate
    slide = contact(t, 0, 1650, 800, .043) + .65*contact(t, .018, 820, 420, .036)
    latch = 1.2*contact(t, .066, 255, 130, .031) + .88*contact(t, .069, 2410, 980, .014)
    save("ammo", normalise(room(.48*slide + latch, .21), .72))


def ant_sounds():
    # Skip the six noise bands per retired ant shot so the remaining WAVs stay identical.
    rng.normal(size=3 * 6 * (rate * 3 // 5))

    # Paired claw contacts and a little scrape, with a harder tick overhead.
    t = np.arange(rate//4) / rate
    for name, hard in [("scuttle", .16), ("crawl", .52)]:
        for i in range(4):
            gap = rng.uniform(.016, .042)
            tap = contact(t, 0, rng.uniform(350, 540), 210, .014)
            tap += .54*contact(t, gap, 730, 290, .011)
            tap += .5*contact(t, .001, 2280, 760, .008) + .38*contact(t, gap, 3110, 950, .009)
            tap += hard*steel(t, [1610+i*97, 2815+i*152], .018)
            drag = contact(t, gap+.005, 1480, 640, .029)*np.clip(.38 + .31*band(t, 94, 80), 0, 1)
            save(name + str(i), normalise(room(np.tanh(.64*tap + .38*drag), .27), .65))


def teleport():
    # Two cues so the charge and pressure wave pan to their respective apertures.
    t = np.arange(rate*3//4) / rate
    u = np.minimum(t / (22/60), 1)
    phase = 2*np.pi*np.cumsum(89 + 260*u**3) / rate
    coils = np.sin(phase) + .45*np.sin(phase*2.015) + .18*np.sin(phase*5.07)
    rush = .37*band(t, 820, 380) + .14*band(t, 3900, 1600)
    charge = (coils + rush) * u**1.45 * np.exp(-np.maximum(0, t-0.34)*85)
    save("charge", normalise(room(charge, .34), .72))

    t = np.arange(rate*6//5) / rate
    phase = 2*np.pi*(62*t + 6.3*(1 - np.exp(-25*t)))
    thump = (np.sin(phase) + .45*np.sin(2.01*phase)) * np.exp(-10*t) * (1 - np.exp(-920*t))
    crack = .48*contact(t, 0, 1520, 980, .028) + .2*contact(t, .012, 4100, 1300, .054)
    air = .32*contact(t, .014, 430, 220, .14) + .13*steel(t, [294, 594, 1205], .23)
    save("arrival", normalise(room(thump + crack + air, .6), .92))


def lift_motors(durations):
    # All shafts run at four pixels per tick. The gearbox takes a moment
    # to come up to speed and winds down just before the brake bites.
    for ticks in durations:
        travel = ticks / 60
        t = np.arange(round((travel+.35)*rate)) / rate
        speed = np.clip(t/.24, 0, 1) * np.clip((travel-t)/.23, 0, 1)
        speed = speed**2 * (3 - 2*speed)
        shaft = 29 + 47*speed + .32*np.sin(2*np.pi*3.3*t) + .14*band(t, 7, 4)
        phase = np.cumsum(shaft)*(2*np.pi/rate)
        load = 1 + .09*np.cos(phase/9) + .05*np.sin(phase/4)
        motor = .8*np.sin(phase) + .38*np.sin(2*phase) + .24*np.sin(3*phase+.45)
        whine = .38*np.sin(phase*6+.27*np.sin(phase)) + .16*np.sin(phase*12.01)
        gears = .24*band(t, 320, 155) + .09*band(t, 1690, 660)
        sound = (motor + whine + gears)*load*np.sqrt(speed)
        sound += .73*contact(t, 0, 275, 158, .031) + .38*contact(t, .035, 1450, 710, .018)
        save("lift" + str(ticks), normalise(room(sound, .28), .61))


def lift_brake():
    t = np.arange(rate*4//5) / rate
    brake = contact(t, 0, 110, 60, .069) + .59*contact(t, .041, 420, 160, .036)
    brake += .55*steel(t, [125, 387, 712, 1584], .088) + .26*contact(t, .033, 1740, 620, .11)
    save("liftstop", normalise(room(brake, .44), .84))


def special_shots():
    t = np.arange(rate) / rate
    latch = contact(t, 0, 1480, 720, .018) + .44*steel(t, [248, 486, 1521], .071)
    thump = 2.3*contact(t, .007, 134, 65, .079) + .53*contact(t, .09, 780, 560, .043)
    save("thump", normalise(room(thump + latch, .42), .86))
    # Keep later effects reproducible after replacing the synthesised rocket launch.
    rng.normal(size=4 * rate)

    t = np.arange(rate*2) / rate
    body = np.sin(2*np.pi*(52*t + 3*(1-np.exp(-21*t)))) * np.exp(-6*t)
    blast = 2*body + contact(t, .005, 90, 55, .29) + .72*contact(t, 0, 460, 280, .13)
    blast += .66*contact(t, 0, 2400, 1620, .034) + .31*contact(t, .06, 860, 650, .22)
    save("burst", normalise(room(np.tanh(blast*.65), .5), .92))


def force_field():
    # A transformer under load. Each partial and the corona noise wrap at 4 s.
    t = np.arange(4*rate) / rate
    phase = 2*np.pi*t
    flux = 100*phase + .08*np.sin(phase*2.25) + .14*np.sin(phase*.75)
    hum = .32*np.sin(50*phase) + np.sin(flux) + .56*np.sin(2*flux + .4)
    buzz = sum(np.sin(k*flux + k*.7)/k for k in range(3, 13))
    air = band(t, 2700, 1220) + .4*band(t, 5800, 1950)
    corona = (.10 + .08*np.sin(flux) + .04*np.sin(phase*6.25)) * air
    voice = hum + buzz*(.9 + .22*np.sin(phase*3.5)) + corona
    save("field", normalise(voice, .72))


def damaged_suit():
    # Uneven breaths inside the helmet. Air drawn through the inlet has a
    # higher, narrower resonance than the warmer breath against the visor.
    breath = np.zeros(10*rate)
    for start, duration in [(0, 1.92), (1.92, 1.75), (3.67, 2.18), (5.85, 1.86), (7.71, 2.29)]:
        for inhale in (True, False):
            length = duration*(.35 if inhale else .48)
            offset = round((start + (0 if inhale else .41*duration))*rate)
            t = np.arange(round(length*rate))/rate
            u = t/length
            # Short intake, longer, slightly ragged release. Shift the emphasis
            # down in frequency as the airflow slows.
            rise, fall = (1.15, .72) if inhale else (.53, 1.65)
            pressure = u**rise * (1-u)**fall
            pressure *= (1 + .075*band(t, 13, 6) + .045*band(t, 33, 9))/pressure.max()
            pitch = rng.uniform(.94, 1.06)*(1.26 if inhale else 1)
            throat = band(t, 435*pitch, 133) + .44*band(t, 260*pitch, 41)
            air = band(t, 1080*pitch, 292) + .34*band(t, 1850*pitch, 390)
            flow = (.56 + .5*u)*throat + (.9 if inhale else .55)*(1-.7*u)*air
            flow += .23*band(t, 615*pitch, 34)
            mask = np.tanh(.44*pressure*flow)
            # The regulator seats between the intake and release.
            if inhale:
                mask += .07*contact(t, length-.062, 1280, 470, .018)
            mask[-240:] *= np.linspace(1, 0, 240)
            breath[offset:offset+len(t)] += rng.uniform(.87, 1.07)*mask
    save("breath", normalise(breath, .75))

    # Dry, close electrical ticks, much shorter than the field switching on.
    for i, gaps in enumerate([(0, .023, .059), (0, .009, .068, .097), (0, .036)]):
        t = np.arange(rate//5)/rate
        fault = np.zeros_like(t)
        for at in gaps:
            fault += rng.uniform(.5, 1)*contact(t, at, 4100, 1900, .006)
            fault += .55*contact(t, at, 820, 303, .013)
        fault += .16*steel(t, [683, 1671, 2580], .036)
        save("fault" + str(i), normalise(fault, .68))


def super_speed():
    # Four seamless seconds at full speed. The game changes the playback rate
    # as the suit accelerates. A slight pitch drift keeps the gears from ringing.
    t = 2*np.pi*np.arange(4*rate)/rate
    shaft = 138*t + .085*np.sin(2.25*t) + .035*np.sin(5*t)
    motor = .42*np.sin(shaft) + .19*np.sin(2*shaft + .8)
    gears = .24*np.sin(3*shaft) + .31*np.sin(6*shaft + .3) + .13*np.sin(11*shaft)
    fan = .33*band(t, 530, 210) + .21*band(t, 1850, 720)
    voice = motor + gears*(1 + .09*np.sin(7.5*t)) + fan
    save("speed", normalise(voice, .8))


def save_station():
    # Relay latch, then two short resonances from the reader.
    t = np.arange(rate) / rate
    latch = .55*contact(t, 0, 1720, 820, .014) + .36*contact(t, .032, 360, 140, .028)
    for delay, hz in [(.045, 587), (.132, 880)]:
        u = np.maximum(0, t-delay)
        latch += .65*steel(u, [hz, hz*2.01, hz*3.98], .102)
    save("saved", normalise(room(latch, .34), .8))

    # A rising current follows the scan. Armour locks at the top of the sweep.
    t = np.arange(2*rate) / rate
    scan = np.clip((t-.17)/.86, 0, 1)
    phase = 2*np.pi*np.cumsum(72 + 156*scan**1.45) / rate
    hum = np.sin(phase) + .5*np.sin(phase*2.015) + .2*np.sin(phase*4.99)
    air = band(t, 1160, 460) + .27*band(t, 4030, 1810)
    charge = (.48*hum + .19*air)*np.minimum(1, 6*t)*np.exp(-np.maximum(0, t-1.01)*22)
    for at in np.linspace(.15, .99, 28):
        charge += .21*contact(t, at+rng.uniform(-.012, .012), 1100+at*2800, 600, .011)
    u = np.maximum(0, t-1.035)
    lock = steel(u, [81, 160, 655, 1290], .21) + .44*contact(t, 1.04, 520, 330, .04)
    lock += .29*contact(t, 1.083, 1850, 910, .025)
    save("rebuild", normalise(room(charge + lock, .42), .92))


def level_report():
    # A short, dry solenoid report under each count, then the heavier
    # two-stage impact of the mechanism locking into place.
    global rng
    rng = np.random.default_rng(1993)
    t = np.arange(int(rate * .18)) / rate
    shot = .68*contact(t, 0, 1540, 1170, .011) + .28*contact(t, .012, 3400, 900, .005)
    shot += .96*steel(t, [163, 327, 1260], .029)
    save("tally", normalise(room(shot, .19), .79))

    t = np.arange(int(rate * .79)) / rate
    phase = 2*np.pi*(63*t + 2.1*(1-np.exp(-49*t)))
    thump = (np.sin(phase) + .45*np.sin(phase*2.04))*np.exp(-10*t)*(1-np.exp(-870*t))
    thump += .58*contact(t, 0, 376, 285, .06) + .57*contact(t, 0, 2400, 1400, .014)
    thump += .36*steel(np.maximum(0, t-.066), [248, 771, 1950], .09)
    save("tallylock", normalise(room(thump, .46), .91))


def cheat_confirm():
    # Suit relay closing, followed by a short rising three-note confirmation.
    t = np.arange(int(.65*rate)) / rate
    cue = .46*contact(t, 0, 340, 180, .032) + .24*contact(t, 0, 2100, 950, .011)
    for delay, hz in [(.008, 330), (.067, 494), (.128, 659)]:
        u = np.maximum(0, t-delay)
        cue += .62*steel(u, [hz, hz*2.01, hz*3.02], .078)
    save("cheat", normalise(room(cue, .23), .82))


def title_glitch():
    # Broken sync on DIS. Leave frames 9 and 10 silent while the prefix is gone.
    global rng
    rng = np.random.default_rng(139357)
    t = np.arange(rate * 19 // 60) / rate
    # A rough 100 Hz mains buzz. Each cycle spits a little high-frequency noise.
    phase = 2*np.pi*np.cumsum(100 + 5*band(t, 36, 23)) / rate
    pulse = np.tanh(6*(np.cos(phase) - .59))
    buzz = pulse - pulse.mean() + .3*np.sin(phase*2) + .18*np.sin(phase*5)
    arc = band(t, 2400, 1350) * (.13 + .36*(pulse + 1))
    # Soften both edges of the dropout to avoid a mechanical click.
    edge = np.minimum(t, 19/60 - t)
    gate = np.clip(np.minimum(edge, np.abs(t - 10/60) - 1/60) / .006, 0, 1)
    save("glitch", normalise((buzz + arc)*gate, .76))


def squelches():
    # A low, damped tear followed by a handful of tiny wet pops.
    global rng
    rng = np.random.default_rng(6108)
    t = np.arange(int(rate * .38)) / rate
    for i in range(3):
        body = contact(t, .008, 190, 130, .061) + .53*contact(t, .016, 680, 440, .046)
        for delay in sorted(rng.uniform(.016, .175, 19)):
            u = np.maximum(0, t-delay)
            pitch = rng.uniform(230, 1370)
            phase = 2*np.pi*pitch*(u + .006*(1-np.exp(-u/.006)))
            pop = np.sin(phase) * (1-np.exp(-1800*u)) * np.exp(-u/.009)
            body += (1.5-delay*6) * (pop + .45*contact(t, delay, pitch*1.6, 630, .006))
        save(f"squelch{i}", normalise(room(np.tanh(.65*body), .15), .83))


def cleaner_engine():
    # Four seconds of uneven combustion, gear chatter and a loaded cutter.
    # Whole cycles and periodic noise keep the loop seamless at varying RPM.
    t = np.arange(4*rate) / rate
    phase = 2*np.pi*t
    shaft = 26*phase + .11*np.sin(1.75*phase) + .055*band(t, 3, 1.8)
    stroke = (.5 + .5*np.cos(shaft))**4
    block = .56*np.sin(3*shaft) + .36*np.sin(4*shaft+.5) + .26*np.sin(7*shaft)
    block += .40*band(t, 97, 37) + .22*band(t, 230, 101)
    cutter = .11*band(t, 640, 320) + .055*band(t, 1880, 790)
    teeth = (.5 + .5*np.cos(phase*6 + .12*np.sin(phase*2)))**6
    engine = block*(.72 + .55*stroke) + cutter*(.65 + 2.1*teeth + stroke)
    save("cleaner", normalise(np.tanh(engine), .88))


machine_room()
footsteps()
effects()
armour()
ant_landings()
breaking_wall()
health_pickup()
ammo_pickup()
teleport()
ant_sounds()
lift_motors((90, 360))
lift_brake()
special_shots()
force_field()
damaged_suit()
super_speed()
save_station()
level_report()
cheat_confirm()
ventilation_fan()
title_glitch()
squelches()

# Keep the original sound set reproducible when adding shorter and longer lift journeys.
lift_motors((30, 45, 53, 173))
lift_motors((23, 38, 68, 105, 150))
cleaner_engine()
