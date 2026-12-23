# Credits

**ReDisAbuse** is by [Phroster](https://github.com/Phroster), with help from Claude Code. It stands on the work of the people below.

## Abuse

*Abuse* (1995) is by **Crack dot Com**, who released the source code into the public domain. The engine here is a Rust port of that code, from [release 0.8](http://abuse.zoy.org/), which **Sam Hocevar**, **Anthony Kruize** and others have kept alive. None of the files under other licences in that release (`src/sdlport`, `src/lol` and `src/tools`) were ported.

The sound effects and music are by **Bobby Prince**, who holds the copyright. They aren't included here. The game reads them from your own disc, along with the levels, pictures and scripts.

## Disabuse

The modern graphics follow [Disabuse](https://github.com/deanthecoder/Disabuse) by **[Dean Edis (DeanTheCoder)](https://github.com/deanthecoder)**, who drew and wrote all of these effects first, in C#. They're ported to Rust in `src/modern`, where each file names the one it follows. If you like how the game looks, star Dean's repository or [buy Dean a coffee](https://buymeacoffee.com/deanthecoder).

Disabuse doesn't state a licence. Ask Dean before you reuse those parts elsewhere.

Some effects come from Dean's library [DTC.Core](https://github.com/deanthecoder/DTC.Core), which has this licence:

> MIT License
>
> Copyright (c) 2024 Dean Edis
>
> Permission is hereby granted, free of charge, to any person obtaining a copy
> of this software and associated documentation files (the "Software"), to deal
> in the Software without restriction, including without limitation the rights
> to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
> copies of the Software, and to permit persons to whom the Software is
> furnished to do so, subject to the following conditions:
>
> The above copyright notice and this permission notice shall be included in all
> copies or substantial portions of the Software.
>
> THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
> IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
> FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
> AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
> LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
> OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
> SOFTWARE.

## Libraries

The Windows download lists the Rust libraries it uses and their licences in `LICENSES.txt`.
