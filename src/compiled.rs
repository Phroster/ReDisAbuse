//! The numbers that the scripts give to things which the engine has to know. Follows `compiled.cpp`.

use crate::engine::Engine;

macro_rules! compiled {
    ($($field:ident $name:literal),* $(,)?) => {
        #[derive(Clone, Default)]
        pub struct Compiled {
            $(pub $field: i32,)*
        }

        impl Compiled {
            fn look_up(mut find: impl FnMut(&str) -> i32) -> Self {
                Compiled { $($field: find($name),)* }
            }
        }
    };
}

compiled! {
    // states
    fall_start "fall_start",
    falling "falling",
    landing "landing",
    pounce_wait "pounce_wait",
    fire_wait "fire_wait",
    ceil_fire "ceil_fire",
    top_walk "top_walk",
    jump_up "jump_up",
    weapon_fire "weapon_fire",
    climbing "climbing",
    climb_off "climb_off",
    climb_on "climb_on",
    hanging "hanging",
    blocking "blocking",
    fly_stopped "fly_stopped",
    fly_running "fly_running",
    fly_start_run_jump "fly_start_run_jump",
    fly_run_jump "fly_run_jump",
    fly_run_jump_fall "fly_run_jump_fall",
    fly_end_run_jump "fly_end_run_jump",
    fast_stopped "fast_stopped",
    fast_running "fast_running",
    fast_start_run_jump "fast_start_run_jump",
    fast_run_jump "fast_run_jump",
    fast_run_jump_fall "fast_run_jump_fall",
    fast_end_run_jump "fast_end_run_jump",
    // types
    mgun_top "MGUN_TOP",
    grenade_top "GRENADE_TOP",
    rocket_top "ROCKET_TOP",
    firebomb_top "FIREBOMB_TOP",
    dfris_top "DFRIS_TOP",
    bfg_top "BFG_TOP",
    ant_roof "ANT_ROOF",
    hidden_ant "HIDDEN_ANT",
    cloud "CLOUD",
    explode3 "EXPLODE3",
    explode5 "EXPLODE5",
    rocket "ROCKET",
    // pictures
    bright_tint "bright_tint",
    health_image "health_image",
    fly_image "fly_image",
    fast_image "fast_image",
    sneaky_image "sneaky_image",
    // sounds that the engine itself plays
    ascream_snd "ASCREAM_SND",
    scare_snd "SCARE_SND",
    aland_snd "ALAND_SND",
    aslash_snd "ASLASH_SND",
    fly_snd "FLY_SND",
    speed_snd "SPEED_SND",
    low_health_snd "LOW_HEALTH_SND",
    button_press_snd "BUTTON_PRESS_SND",
}

impl Engine {
    /// Reads those numbers once all scripts have run.
    pub fn look_up_compiled(&mut self) {
        let mut missing = Vec::new();
        self.s = Compiled::look_up(|name| {
            let n = self.global_number(name, -1);
            if n == -1 {
                missing.push(name.to_string());
            }
            n
        });
        // The original asks for a gun that its scripts never got.
        for name in missing.iter().filter(|n| *n != "BFG_TOP") {
            self.script_error(&format!("the scripts do not define {name}"));
        }

        self.bad_guys = vec![false; self.types.len()];
        let mut list = self.global("bad_guy_list").unwrap_or_default();
        while list.truthy() {
            let n = self.number(self.car(list));
            match self.bad_guys.get_mut(n as usize) {
                Some(bad) => *bad = true,
                None => self.script_error(&format!("bad_guy_list has no object type {n}")),
            }
            list = self.cdr(list);
        }
    }
}
