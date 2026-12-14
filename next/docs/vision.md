# Vision: a bare-metal learning workbench

The user's direction, set out on 2026-12-08: Kitsune OS becomes software for learning the
Raspberry Pi's hardware and operating system design at the bare-metal level, one component
at a time. You learn a piece of hardware, poke its real registers while Kitsune keeps
running, write small pieces of assembly, and boot code of your own for real, landing safely
back in Kitsune afterwards. Decided in conversation, item by item; what's still open is said
where it comes up.

## Principles

- **It's a toy.** The Pi is played with like a game, and blinking a light is the game;
  emergence comes from combining what you've learned. So every level ends in something you
  see or hear; changing something shows its result within a second or two, bare metal
  included; breaking things is safe and part of the fun, as anything always leads back to
  Kitsune; nothing is locked or lost, and there are no failure screens. Inspired by, not
  copying, Zachtronics' TIS-100, SHENZHEN I/O and EXAPUNKS, and Human Resource Machine,
  which make assembly a toy. The difference: here the toy is real hardware.
- **Discovery first.** The user's, 2026-12-11: people figure things out for themselves as far
  as they can, and Kitsune steps in to rescue or explain only when they need it or ask. A hint
  invites rather than explains: the Playground says only "Hold {RT}", in the corner nearest
  RT, and what it does is a surprise to find.
- **Controller first.** The user's, 2026-12-09. Everything is designed for a controller, then
  adapted to a keyboard and mouse. See "Controller first", below.
- **Assembly first.** Everything can be done in raw assembly, only less conveniently, so
  anything above it (nodes, recorded sequences, message composers) waits until the assembly
  editor and the ways of running code are a stable foundation.
- **No text editors.** Programs aren't built from text but from data, in relationships;
  editors are views onto it. Learners think about what an instruction is in binary, on disk.
- **Everything can be changed, and what matters most resists most.** The user's, 2026-12-09.
  What we build is our opinionated setup, and every part of it can be changed by whoever
  wants to, for better or worse. Resistance guards against accidents, not against the user:
  a game's controller layout is easy to change, the system modes' harder, and the system
  button hardest, perhaps a file on the card and a reboot. We needn't make the hardest things
  easy, but never prevent them, or prevent someone rewriting Kitsune so that they are.
- **Let people do what they want, if there's no clear downside.** The user's, 2026-12-09, on
  entering even a 2-bit field in hex: being silly isn't a reason to prevent something.
- **Aesthetics first, accessibility as a setting.** The user's, 2026-12-11, choosing colours
  for the memory viewer: by default, choose what looks best; accessibility matters, and is
  offered as settings, such as other colours for colour blindness, rather than shaping the
  default. Colours are softened rather than pure, to take the edge off: a warm red such as
  `#E5534B` rather than `#FF0000`. Pure colours are kept for a display that can only show
  a few.
- **Nothing on a menu for show.** The user's, 2026-12-09: an option appears once it does
  something.
- **A screen shows a controller's inputs or a keyboard's, never both.** The user's, 2026-12-09.
  See "Instructions follow the device last used". The one exception is the Title screen.
- **The instruction table is the model for screens of choices.** The user's, 2026-12-09,
  after trying it: everything shows at once, grouped under plain headings, each entry with
  its whole code in small button pictures right beside it, then its name and a few words on
  what it does. Nobody has to put a code together from a heading and an entry. See "The table".
- **Choosing closes the menu.** The user's, 2026-12-09, after trying the system button:
  whatever selects things closes the moment a choice is made, at the end of its last branch,
  rather than when a held button is let go, unless it's explicitly made or configured to
  stay. The wheel already did.

## Controller first

The user's principle, 2026-12-09, after the web's "mobile first": design each feature for a
controller, then adapt it to a keyboard and mouse. The controller is the tighter limit, with
few buttons and no typing, so what works well there is simple enough to work anywhere, while a
design that starts from a keyboard leaves the controller a slow imitation of one. It also suits
a toy that's played like a game.

It isn't controller only. Everything should be reachable on a keyboard too, and the other way
round, as "Keyboard and controller parity" in `CLAUDE.md` has it. This says which comes first.

What it has meant so far, each with what we built:

- **Choose, don't type.** Inserting an instruction on a keyboard is typing its first letters. On
  a controller it isn't an on-screen keyboard but the table: every instruction at once, and two
  buttons for any of them. Numbers are entered a press to a hex digit, each button standing for
  some of its bits.
- **Go straight there.** Stepping through a list is slow without a mouse, so a held trigger
  gives everything a code: one button for an item on the Menu, two for any of 32 rows in the
  editor.
- **Hold to open, let go to cancel.** A few buttons do many jobs by changing what they mean
  while another is held, and letting go gets out: the left trigger to select, the right one for
  commands, and View for the system. Nobody is left in a mode they've forgotten. The stick
  wheel, from before this, is the exception: letting go of it inserts what's chosen.
- **Show the buttons, where they're needed.** Nothing has to be remembered before it's useful:
  codes are pictures right beside what they do, and the help line names what works right now.
- **Places never move.** A code stays with its instruction, or its place on the screen, so
  beginners read it and practised hands stop looking.
- **Guard what's easy to press.** Buttons get pressed without thinking, so B never leaves
  the editor, Restart's code on the Menu only selects it, and deleting a program asks first.
- **Share actions, not gestures.** Each device does the same thing in its own best way: two
  buttons or a few letters both insert.
- **Don't make screens sparse.** Few buttons needn't mean little on the screen: the table shows
  19 instructions and what each does.

For a new feature, ask first how it's done with a controller in hand, and try it on one. If the
answer is "type it" or "point at it", it isn't designed yet. Naming a program still fails that:
it's planned for a keyboard, then an on-screen one.

## The baseline

A Pi, power, a monitor, and a controller, or a keyboard and mouse: either should be enough.
Everything is done on the Pi's own screen,
and extra hardware unlocks more: Ethernet or Wi-Fi, a USB-serial adapter, things on the GPIO
pins, headphones. Installing is flashing one card image, which should include
`hdmi_force_hotplug=1`, `hdmi_group=1` and `hdmi_mode=16` in `config.txt`, so the screen
works whatever order things are plugged in (see `TODO.md`).

## Levels and skills

- **A level** is one activity: a short explanation of one component, a live view of its
  real registers, one small exercise, and a **goal** checked on the hardware, such as the
  LED lighting. You **clear** it. The order roughly follows the path this project took,
  starting with what needs nothing extra: the activity LED first, then the timers, the
  random number generator, the temperature sensor, the mailbox and framebuffer, the keyboard
  and mouse, interrupts, the caches and the MMU. Choosing the actual levels waits for the
  editor and a way to run code.
- **A level's goal is checked on the state its program leaves,** decided with the user on
  2026-12-11: any registers (x0 by default, or whichever the level names), the flags, its
  memory, and later hardware such as the LED. The program is run on randomized inputs, so an
  answer written in can't pass, as LeetCode and the programming games Human Resource Machine,
  TIS-100 and Shenzhen I/O do. The first levels check computation, inputs in registers and the
  answer in x0; hardware goals come later through the same check.
- **A level is Rust in a `levels` crate,** host-tested, agreed with the user on 2026-12-11: its
  name, Aki's lines (each with her expression), a starting program, a function making one
  random case's inputs, a function giving what the answer should be, which registers, flags
  or memory are compared (x0 by default), fixed edge cases always tried, and its pitfalls. A
  shared runner tries each case and reports the first difference; a level can bring its own
  check instead. Code rather than a data file, as levels need real logic, as TIS-100's
  puzzle editor does in Lua; a file format can come later.
- **Constraints, optional per level** (the user's idea, the same day): at most so many
  instructions, its rows (`most_rows`, since 2026-12-13, for World 8), and at most so many executed, counted by the CPU's performance
  counter for instructions retired at EL0, the same every run, where time and cycles vary
  with interrupts and caches. The same count is the step limit that fails an endless loop.
  Either can be a rule or, later, a goal to beat, as the Zachtronics games' histograms of
  cycles and size are.
- **A check runs** (agreed 2026-12-11) the level's fixed edge cases first, chosen to catch the
  mistakes that can be foreseen, then its random cases: 10 by default, and each level can set
  its own, fewer where a case is slow on purpose, so a check takes a few seconds at most. The
  first failure stops it. Each case starts fresh, as every Den run does, runs at full speed
  under the step limit (the level's, or a generous default), and cases go across frames so the
  screen stays live. A failure shows the inputs, then what was expected and what came out for
  what's compared, and offers to step through that very case. A pass shows the program's size
  and the instructions it took. Random inputs come from the RNG200; the `levels` crate takes
  any source, so its host tests use a seeded one and repeat exactly.
- **Pitfall hints** (agreed 2026-12-11): after the first failure the rest of the cases still
  run, and the panel shows the simplest failed case, the first in running order. A level's own
  pitfalls are tried first, then general ones every level shares: the answer in another
  register, off by one, never finishing (the step limit), crashing (Den's explanation, in Aki's
  voice), breaking a constraint. Each pitfall is a function over every case's result that
  decides whether it applies, with a shared default, "explains every failed case", so a
  systematic mistake and one only some inputs show are both caught, and a coincidence on one
  case isn't. Unmatched, Aki suggests stepping through the failed case. Later, perhaps hints
  that grow more direct with each failure.
- **The screens** (agreed 2026-12-11): Levels is the Menu's first item. A Levels list like the
  Programs list, each with its state's mark and LT codes. The marks are icons left of each
  title, from `scripts/make-icons.py`, the user's picks from mock-ups on 2026-12-12: how far
  the learner's got, a dim dot for new, holding the place of what isn't there yet, an orange
  star for passed and a blue outlined check for known, then its kind, Aki's speech bubble for a
  lesson and a terminal's prompt for a level with code. A score's icons are to come. A level opens on Aki full-screen,
  with her bubble, a line at a time on A, her expression changing with each; she slides off as
  the editor opens on the level's program, with the goal on its top line. There, running is
  checking, every case; stepping steps through the first edge case; Y still explains, and
  something like View replays her introduction. She slides back on for the verdict: a failure
  with its case and hint, A to step through it and B back to the program; a pass with cheering,
  its size and instructions, and the next level. Full-screen rather than in a corner, the
  user's choice, as the editor's panel is full and she can slide in and out.
- **Saving progress** (agreed 2026-12-11), in TaigaFS: one `progress` file, a line per level by
  a short permanent name (`add`, not its place in the list, so adding or reordering levels
  never mixes progress up), with its state and the best size and instructions so far, for
  stars or histograms later; the unlock gauge's points will go there too. The learner's program
  for each level is its own file, such as `level-add.prg`, saved as the editor saves, kept off
  the Programs list. A level opens the same whether it's marked known or not. Known can be
  unmarked, back to not started; clearing a known level makes it achieved; achieved stays.
- **The first coding level sets a register** (agreed 2026-12-11), before `add`, which asks for
  the right form of an instruction as well as the controls: "Put 42 in x0" with one `movz`, as
  Human Resource Machine's first level only carries boxes, to teach the controls. The number is
  in decimal, so typing `#0x42` (66) is the slip that shows hex isn't known yet. A constant
  needs one case, not random ones: `random_cases: 0`, with x0 starting at a fixed value that
  isn't 42, so doing nothing fails. Hints: the hex slip, the wrong register, a shift. The shared
  "answer in another register" hint wants 2 failures, or every case when there are fewer, so
  it serves a one-case level too. Built 2026-12-11, with x0 starting at 7; the hex slip's hint
  explains 0x but recommends no lesson yet, as there are none.
- **A hint can recommend a lesson** (the user's idea, 2026-12-11): the hex slip offers the hex
  lesson. So learners can start in the early middle rather than at the very beginning, and
  their mistakes send them back to what they need, while someone who knows it never sees it,
  as Duolingo's placement test and Khan Academy's course challenges let people test out, but
  through the real work. Advice, never a lock.
- **Grades** (agreed 2026-12-11): a pass also earns a score, saved, to come back and beat. Each
  level has a par per measure, the best known solution, and says which measures count: size
  (its rows), memory (what's allocated, at its peak, used or not: chosen in pages before the
  run at first, mapping that much of Den's memory, and later asked for by a call such as
  `brk`) and speed (instructions run, once the PMU counts them). Each measure gets one to three
  stars against its par, one for a pass and three at or under it; perfect is three in every
  measure, which can be chased one at a time, as Opus Magnum's histograms can. The best of each
  is saved in `progress` and shown on the Levels list, and a worse retry never lowers it. Aki
  names the par when a pass falls short.
- **Lessons without code** (the user's design, 2026-12-11), so that someone who knows nothing
  about computers, the user's example a grandma, can go step by step to running their own
  programs. Aki explains a little, then asks a question to check it's understood, and so on.
  Questions are random where they can be, generated as a level's cases are, so answers can't
  be memorised, and get hints as levels do. Kinds:
  - **Pick one on LT:** "Which register has 412 in it?" over the registers shown in hex, or
    "Which instruction adds two registers together?" over a list of 8.
  - **Enter a number** with the hex entry the editor uses: "What's in register x3?", shown in
    one base and answered in the other.
  - **Widgets:** a display made for the lesson, to work until it shows the result asked for,
    such as eight switches to set to make 0x2a.

  A rough first path: counting in other bases; bits and bytes; reading and writing hex; what a
  register is; what an instruction is, then the `movz` level.
- **The first version** (built 2026-12-11) has one level, `add`, then `movz` before it, and
  differs from the above where something it needs isn't there yet. A case may run for 100 ms, about 150 million
  instructions, in place of the step limit, so a program that never finishes fails every case
  in under 2 seconds. Aki's screens redraw rather than slide. A pass shows how many cases
  passed, but not the program's size or the instructions it took. The `progress` file has
  "known", but nothing marks it yet. Nothing deletes a level's program or progress, so a level
  can't be started afresh.
- **More levels, and the first lesson** (built 2026-12-12, the user's go-ahead to make as many
  as Claude liked): the list became levels *and lessons*, each an `Activity` in `LEVELS`, and
  progress keeps a lesson's pass as a level's. After `movz` and `add` come `sub` (the order
  matters; 3 minus 5 wraps), `mul`, "Keep the larger number" (the first branch, whose edge
  cases with the top bit set catch a signed condition), "Add up 1 to n" (the first loop,
  whose case of 0 catches a loop that only checks at its end) and "Count the 1 bits". Each
  has hints for its foreseen mistakes. They check registers only: the memory-copy levels
  wait for a level to set up and compare memory. The hex lesson comes first: thirteen steps,
  five of them questions made afresh each time, every wrong choice a particular misreading
  with its own hint, such as reading hex as decimal or the digits the wrong way round; a
  wrong answer gets its hint, then a question about another number. It's multiple choice,
  with Up, Down and A, or a number key, not on LT or by entering a number, as how hex is
  entered is to be revisited first. `movz`'s hex slip now names the lesson.
- **The list pages, eight to a page** (the user's choice, 2026-12-12, over smaller text, which
  is read from across the room): one level for each code of one button, so holding LT jumps
  to any on the page, as on the Menu. Left and Right, or the right stick, turn the page,
  keeping the place on it; Up and Down go through the whole list. Chapters could be the page
  breaks later.
- **Lessons are named plainly,** as levels of another kind, the user's call on 2026-12-12:
  "Counting in hex", not "Lesson: counting in hex". An icon may later say what kind each is.
- **The numbers lesson** (the user's design, 2026-12-12), second, after hex: entering numbers
  with the controller, so for a controller only, the user's call, as a keyboard just types
  them. Aki coaches two in hex and two in decimal a press at a time, from the number as it
  stands (`levels::coach`): the next button, by its picture, or what went wrong and how to
  undo it, as "Oops, that's 0x21. LB erases the last digit." or "That's a place too many: LT
  takes it back." Then three of each are left to the learner, picked afresh and each harder
  than the last, up to 4 hex digits or 60,000; in decimal either mode will do. A wrong finish
  says what was entered and starts again.
- **Concurrency levels** (built 2026-12-13, World 9): a race seldom shows in random runs, so
  they force the interleaving instead, as Microsoft's CHESS and Rust's `loom` try each
  interleaving in turn. A level runs its program as two threads on one core, sharing its
  memory, each with its number in x1 and a stack of its own, Den stepping them an instruction
  at a time as `den::threads` says: each going first, turns of 1 to 3 instructions, and one
  thread stopped after each of its first 13 instructions while the other runs, as most races
  need only one preemption, 31 cases in all, with no random ones. Exclusive loads and stores
  are carried out by Den when stepping, as a step clears the A72's monitor (`hardware-notes.md`),
  each thread with its own monitor, cleared by the other's write to what it watches, as on real
  cores; clearing it on every switch, as an OS does, livelocked every atomic loop under turns
  of one. A failure says how the threads took turns. Levels: Two at once, Count together, Take
  the lock, Wait for it. Next: stepping through a failed case with threads, which the editor
  can't show yet, so A goes back to the program; then real cores, as `multicore.md` plans.
- **Copying memory, then overlapping copies** (the user's note, 2026-12-11, for when we get
  there): obviously we're going to teach copying data from one memory address to another, but
  after a really basic example, where they copy something like 64 bytes from address 1000 to
  address 2000, we do another one where the addresses overlap in different directions, to
  catch them off guard. They need to move a series of bytes from location A to location B,
  but the data already overlaps into B in the first place. This teaches why, when copying
  data, you need to check whether the memory overlaps, and if it does, start copying from the
  tail rather than the head. Show each permutation of the problem, so they learn that copying
  memory isn't as simple as moving bytes from here to there.
- **Worlds, numbered as Mario's are** (the user's idea, 2026-12-13): levels come in worlds,
  each a small chapter, and a level is numbered by its world and place, as 2-3, the third in
  world 2. Levels opens on the worlds, a row each with its tile and how many of its levels
  are done, and choosing one opens its page of the list, the user's idea the same day; B goes
  back to the worlds. A world is a page of the list, so at most eight, one for each code of one button,
  the page titled with its name and icon. Progress stays under each level's permanent name,
  so levels can move or be put between others without losing anything. Planned, with ★ for
  those that exist: **1 Numbers**: Counting in hex ★, Entering numbers ★, Typing words ★,
  Counting in binary ★, Negative numbers ★. **2 Arithmetic**: Put a number in a register ★, Add ★, Subtract ★,
  Multiply ★, Divide with a remainder ★, Negate ★. **3 Bits**: Shift to multiply and divide ★,
  Keep and set bits ★, Swap two registers ★. **4 Choosing**: Keep the larger number ★, Absolute
  value ★, Clamp to a range ★, The sign of a number ★. **5 Loops**: Add up 1 to n ★, Count the 1
  bits ★, Raise to a power ★, Greatest common divisor ★, Fibonacci numbers ★, Collatz steps ★. **6 Memory**: Load a number ★, Store a
  number ★, Pick out a byte ★, Add up a list ★, Largest in a list ★, Reverse a list ★. **7 Memory
  2**: Copy bytes ★, Fill memory ★, Length of a string ★, then copies overlapping ahead ★,
  behind ★ and either way ★, as the user's note below asks. Aki doesn't warn of the overlap:
  the overlapping copies introduce themselves as the plain one did, and the failure teaches
  it. A failure in a memory level shows the bytes under her bubble, started, wanted and got,
  as the user chose from mock-ups on 2026-12-13.
  **8 Functions**: Call a helper ★, Save the return address ★, Recursion ★. A check sees only
  what a program leaves, not whether it called anything, so, as the user chose on 2026-12-13,
  the first two limit the rows: they open on a helper already written, with room to call it
  but not to write it out again. The editor's title shows the rows against the limit, red
  once over, and a check over it says so and runs nothing. Forgetting to save x30
  never finishes, with its own hint. Recursion adds up a tree in memory, where calling itself
  is the short way, though not enforced. **9 Race conditions** ★, below. **10 Hardware**
  (built 2026-12-13): Light it by hand and Blink it by hand, in the register explorer, then
  Light the LED and Blink it in code, through the virtual GPIO under "Den" below. The worlds
  menu fits ten; an eleventh needs it to scroll or page. Next there: a level
  that keeps pins 40 and 41's functions, the sound's, as writing `GPFSEL4` whole clears
  them, with the virtual GPIO starting as the real one is; and a visible blink, once a level can wait on a timer, as
  Den stops a case after 100 ms. Slices: worlds, sets and the legend on today's levels; then worlds
  1 to 5's new levels, which need nothing new; then a level setting up and checking memory,
  for 6 and 7; then 8.
- **Sets cut across worlds** (the user's idea, 2026-12-13), the skills below by another name:
  a level belongs to one world but can count toward several sets, as "Sum a list" is Loops
  and Memory, or a later one Memory 2 and Race conditions. Each set has a small icon, shown
  on the right of the level's row for the sets other than its world's. Holding the system
  button on the Levels list shows a legend of every icon there: progress, kind and sets.
- **Hands-on levels, a third kind** (the user's idea, 2026-12-13), beside lessons and coding
  levels: no code, but a device's registers in the register explorer below, its bits flipped
  and values set by hand, with the D-pad to move, A to flip a bit and the number entry for a
  value, cleared when the hardware ends in the goal's state, such as the LED lit, or blinked:
  on, off and on again. As the Altair 8800's front panel was programmed, a switch a bit.
  **Built 2026-12-13** for the LED, `levels::HandsOn`, with a switch for its icon: Aki
  introduces it, then the explorer shows the GPIO's four registers that drive it, and the
  level's passed the moment the virtual GPIO is as it wants, with the real LED following.
  Only flipping a bit, so far; a field's value through the number entry comes next.
  Hardware worlds go **by hand, then in code**: light the LED by hand, blink it by hand, then
  each in code, so the code does what the learner has already done. Page tables too, built by
  hand before in code, but in a sandbox: tables in Den's memory, the learner's own, with the
  check translating addresses through them, never Kitsune's. The explorer and the register
  descriptions aren't built yet; handing a device to a level is, for the GPIO.
- **A skill** is a named group of levels, each mandatory or optional, such as "64-bit ARM
  tier 2" or "the MMU"; one level can count toward several skills. Skills have **tiers**,
  which are just skills requiring the one before. A level lists the skills, or occasionally
  single levels, it assumes you know: advice, never a lock.
- **States:** each level and skill is **not started**, **known** (marked "I already know
  this", taken on trust; it counts for prerequisites only), or **achieved** (the goal was
  cleared, which earns an **achievement**; marking known never does). A known one can still
  be achieved later, and nothing takes an achievement away. A fourth, **started**, for
  resuming, waits for an editor with work worth resuming. Progress is saved on the SD card.
  Floated, not decided: achieving a whole skill earns the kitsune a tail, as in folklore a
  kitsune grows one with age and wisdom, up to nine.
- **Floated, not decided (the user, 2026-12-11): unlocks.** Initially, when you start up the
  OS, Aki only has one pose, and maybe a couple of mouth expressions and a couple of eyes. To
  unlock the rest of the poses, eyes and mouths, and then the glasses and the ears, you
  complete various levels. Every level you complete contributes some number of points to an
  unlock gauge, and you keep putting points in until you unlock everything, which makes a fun
  motivation for doing the levels. Other things can be unlocked too, like different games.
  Not to be worked on yet.
  Added the same day: even after this is implemented, Aki starts at her lowest, the PC-98
  resolution, and you unlock clearer and better versions of her. At the beginning, during
  some intro, she's shown in full resolution with a bunch of poses, but then some sort of
  catastrophe happens, and the story of the game is that we're helping fix the operating
  system and rebuild it piece by piece by doing the different levels.

## The screen: scenes

Decided 2026-12-08. What's on the screen is a **scene**, as Godot calls them, which leaves
room to compose them later, a scene drawing child scenes. Prior art: libGDX's `Screen` and
`setScreen`, Godot's scenes.

- One scene is active at a time. The main loop gives it each frame's input, and it draws on
  the hidden buffer, so flipping makes every scene tear-free. A scene is told when it's
  shown, and draws itself whole then, each frame, and when it's hidden.
- Switching is a request a scene returns, which the main loop carries out between frames, so
  a scene's logic can be tested on the host with made-up input.
- Input is events, in one queue: keys, as which key rather than a character, so the arrows,
  Enter, Escape, Tab and Backspace work, from USB, serial and the page; the mouse; later
  controllers. Keys no longer go straight to the console as typing, and no single key starts
  anything: things start from the menu.
- The console keeps its text in memory, still goes to serial and the page, and is drawn only
  in a scene of its own.
- **Scenes are a stack,** decided with the user 2026-12-08, as phones' back buttons and
  *Game Programming Patterns*' pushdown automata are: opening a scene pushes it, and Escape
  or a tap of a controller's View pops back to the one below. It's a stack of scene names,
  not of live scenes: only one is ever alive, as some own things only one may, such as the
  turning logo's pixels, so popping shows the one below afresh. **What a scene keeps
  across that lives outside it:** the Menu's last choice, and the editor's whole state,
  saved to the card only on leaving it.
- **A scene can also replace itself with another,** the user's idea on 2026-12-09, as Unix's
  `exec` does a program: leaving the new one goes to whatever was below the old. The Title
  screen does this with the Menu, which is then the bottom of the stack, and pushes the rest.
- **Leaving the last scene opens the default one,** the Title screen, so the stack is never
  empty and nothing needs to be kept at the bottom. Both are the user's, the same day; until
  then the Title screen was always at the bottom. The rules are in the `scenes` crate.
- **A message can do the same,** `cargo input scene playground`, so a check goes straight to the
  scene it's about, and changing the menu can't break it.
  B never pops a scene you work in, where it's a step back; a page only for reading, such
  as an instruction's reference, closes itself on B.

Built so far, on 2026-12-08: the loop and key events (`kernel/src/scene/`, `kernel/src/input.rs`),
Title, Menu, Playground and Console, and the assembly editor's first slice. The rest of the list below is still to come, and so are the mouse as
events and testing scenes on the host. Choices made while building:

- A page command at the Title screen or the Menu goes on to the Playground and takes effect there
  too, so a check that presses one, such as `check_tone.py`, works the same from a fresh boot.
- The menu's pointer is the emblem at a quarter of its width and height, 42x64, the user's
  choice after first trying half, 84x128, over the 26x40 above; the items stayed 150 pixels
  apart. `make-assets.py` makes it from `logo.png`.
- The menu opens on the assembly editor, the user's choice on 2026-12-09; before, it was the
  Playground. Items not built are dimmed, and picking one has her
  apologise; none are, since the assembly editor's first slice.
- The Console uses the whole width of the screen, 119 columns, and opens with the newest of
  the console's history that fits, whole lines laid out as they'll be drawn, so what's printed
  next follows on. Checks opens it and runs them there. Since 2026-12-12, the user's ask, text
  feeds in at the bottom and scrolls up, as a usual console's does. The Playground had 64 columns of it on the left until 2026-12-11, when
  the user took them out, as the Console has its own scene.
- Escape in the Menu goes back to the Title screen, as nothing else is open.
- A terminal's arrow keys, sent as escape sequences over serial or the page, are read as arrows
  (`hid_report::terminal`), so the menu can be driven without a USB keyboard.

The scenes so far:

- **Title**, the Title screen, called Boot until 2026-12-09, when the user renamed it as games
  do. It may be where someone logs in or chooses who they are one day, as a desktop's login
  screen is. On every boot, `cargo pi` reloads too: the fox emblem centred, "Kitsune OS" below
  it in the console's font pixel-doubled, for a chunky retro look (a title drawn as an image
  could come later), and once loading is done, chiefly USB and the card's images rather than
  DHCP, "press any button" (first "key", until the user changed it for controller first on
  2026-12-09), centred between the title and the bottom, throbbing like an
  arcade's "press start": fading from black to white and back every 2 s, the user's choice
  on 2026-12-08, in place of a blink. Once DHCP gives an address, "Server running at
  http://<address>" shows near the bottom, so the control page can be found; until then,
  "Connecting to the network...", the user's wording, 2026-12-13, from the splash onwards,
  while a cable has a link, Wi-Fi is joining or joined, or the cable's first 5 s, before its
  link can be up. With none of those, the line's empty. Any input from anywhere counts as the key, so nobody
  is trapped and tests can get past it. The boot log goes to the Console scene, serial and the
  page, not over the emblem.
- **Menu**: Aki on the right, where her art is framed, as host, and the items down the left. The
  highlighted item changes her expression and shows a short speech bubble saying what it is;
  she blinks while idle, talks while a bubble appears, and her voice line may play when the
  menu first opens. A small copy of the fox emblem, about 26x40, made from `logo.png` by
  `make-assets.py` in its colours, points at the highlighted item, perhaps bobbing while
  idle. Up and down move, Enter picks, Escape goes back to the menu from any scene but Title;
  hovering and clicking do the same. Items to start: Assembly editor, Playground, Console,
  Checks (shown in the console), Restart.
- **Playground**: today's demo, Aki in the middle, the logo, the square, the cubes. The PC
  page's commands act on it; "run the checks" stays available anywhere, as a developer's tool
  for testing without a keyboard. **Holding RT shows a code beside each thing that can
  change,** with what it is now: her ears, glasses, eyes, mouth, pose and look, and the cube
  in the logo's place. A tap goes on to the next value, round to the first, as the user asked
  on 2026-12-11, so a setting with many values, the mouth's seven, takes several. Nothing
  shows until RT's held, but a hint at the bottom left saying so.
- **Console**: the boot log and live output, and typing to it as now.
- **Editor**: the assembly editor, below.

## The assembly editor

64-bit ARM (AArch64) first, a small subset growing with the levels: regular, every
instruction exactly 4 bytes, and what the Pi 4 and Kitsune run. 32-bit A32 later, as its own
skill taught by comparison; Thumb, whose instructions are 2 or 4 bytes, last if ever, perhaps
as a level on why variable lengths make tools harder. Prior art: Cambridge's *Baking Pi*,
bare-metal Pi assembly in 32-bit.

It's a structure editor, not a text editor:

- Each row is one 32-bit instruction word, shown as its mnemonic and operands, its bits in
  coloured fields, and its hex.
- Instructions are built, not typed: pick one from a searchable list, which is the lookup and
  the autocompletion, then each operand from a register picker or a number field. Nothing is
  parsed.
- Alongside the bytes, a separate layer holds what the CPU doesn't need, like an ELF symbol
  table: names of places, which branch targets which instruction as a relationship, and
  notes. Inserting or deleting moves what follows by 4 bytes, and the editor re-encodes the
  branches. It shows clearly which parts are real bytes and which are only for people, which
  is a lesson in itself.
- A program is its instruction words, exactly what runs, plus that people layer, saved
  together in our own binary format, in the filesystem below, never as assembly text.

Prior art: structure or projectional editing (JetBrains MPS, Unison, Smalltalk images), and
ImHex's and the 010 Editor's patterns for showing raw bytes as fields.

The instructions come from the `aarch64` crate: encoding, decoding, and writing each as
text, for 198 forms, 101 aliases and 662 system registers' names so far, generated from Arm's open-source Machine Readable Specification
(BSD 3-Clause), which has every encoding and its syntax but no descriptions, so the lookup's
plain words are ours to write.

**The recognized tier,** for the words the forms can't read, on 2026-12-11: all 1,047
encodings the Pi 4's processor has, by `scripts/make-recognized.py`, with no hand work. It
knows which encoding a word is, its mnemonic, and where its fields are under Arm's names, but
not what they mean, so it shows `ldrh ...` dim, and in the panel the encoding's name and its
bits coloured by field, without values. The processor is a Cortex-A72 without the
cryptography extension, so Armv8.0-A with FP, Advanced SIMD and CRC32: a word no encoding
matches isn't an instruction on it, and shows as `.word`. Two limits, from Arm's data: its
open release has no pseudocode, so values its fine print reserves, such as a 32-bit shift by
32, are recognized though the Pi would refuse them; and it fixes registers that the
Armv8.0-A manual only says should be all ones, such as exclusive loads' `Rs`, because later
extensions took the other values, so those rare words aren't recognized though the Pi would
run them. Text tells apart only partly: ASCII often lands on Advanced SIMD encodings.

**One list of forms, for reading and writing,** the user's choice on 2026-12-11: every form
is defined once, in the crate. Reading (the memory viewer, the editor's rows) decodes all of
them, so it can grow quickly towards the whole kernel; writing offers only those chosen for
it, in the controller's table as now and through the same filter in the keyboard's insert
list, so what a beginner meets still grows with the levels. The catalogue is the one exception, offering
everything: see "The catalogue" below.

**Aliases, both,** the user's choice on 2026-12-11: rows show an instruction by its alias,
as listings and Arm's manual do (`cmp x1, x2`, `mov x0, x1`, `lsl x0, x1, #4`), and the
selected one's bit panel shows the real instruction under it, with its form's name and its
bits coloured as that (`is subs xzr, x1, x2`), as the CPU has no `cmp`. Writing an alias, if
it's offered, inserts the real instruction with the alias's fixed parts filled in.

**Kinds of operand for more instructions,** agreed with the user on 2026-12-11, for the
batches in `TODO.md`:

- *A choice from named values,* as shift types and conditions are: extends (`uxtw`), barrier
  options (`sy`, `ish`), and system registers by name (`SCTLR_EL1`), picked from a searchable
  list rather than entered as five numbers.
- *A number split across fields,* as system registers already are inside the crate: `adr`'s
  offset and `tbz`'s bit number. Entered as one number. `adr` and `adrp` show the address they
  make, as branches do, `adrp`'s counted in 4 KB pages.
- *A number that may not be encodable,* such as `and`'s bitmask immediates, where `#0xff` can
  be and `#0x123` can't: entered as now, and red when it can't be, as a number too big for
  its field already is.
- *Writeback is forms, not a kind:* `[sp, #16]!`, `[sp], #16` and `[sp, #16]` are three forms
  in Arm's specification, and three entries to choose between.
- *An alias* is its real form, the operands it fixes (`xzr` for `cmp`) and how it's written.
  Reading tries the aliases first; writing one inserts its real form.

### Its screen

Decided 2026-12-08. On the left, the program: a row per instruction with its address, its
text, its hex, and its name or note, and an arrow in the margin from each linked branch to
its target. On the right, the selected instruction up close: its text, its 32 bits as boxes,
each field coloured and named, its operands, and our description of it. Along the bottom, a
help line of the keys or buttons that work right now, as games show button prompts. Inserting opens the
searchable list over the right panel. Aki isn't in it, to leave room; she could pop up later.

```
┌─ program: blink ──────────────────────────────────┬─ the selected instruction ────────────────┐
│ ADDR  INSTRUCTION             HEX        NAME/NOTE│  add x0, x1, #4                            │
│ 0000  movz x0, #0x3F20, lsl #16  d2a7e400  gpio   │ ┌──┬──┬──┬──────┬──┬───────────┬─────┬─────┐│
│▶0008  add  x0, x1, #4         91001020            │ │sf│op│S │100010│sh│   imm12   │ Rn  │ Rd  ││
│ 0010  b    #-8          ──┐   17fffffe  loop      │ └──┴──┴──┴──────┴──┴───────────┴─────┴─────┘│
│ 0014  ...               ◀─┘                       │  Rd: x0    Rn: x1    imm: 4    shift: none │
├───────────────────────────────────────────────────┴────────────────────────────────────────────┤
│ ↑↓ move   Enter edit   type to add   Delete remove   Esc menu                                  │
└────────────────────────────────────────────────────────────────────────────────────────────────┘
```

### How editing feels

Controller first, as everywhere: see "The table" for inserting, and "Trigger mode" for going to
a row. What follows was designed for a keyboard, before that was decided, and the controller's
buttons do the same actions, but for typing. The mouse is to follow.

- **On the program:** up and down move, Page Up and Page Down jump. Typing a letter opens the
  list already filtered by it, and Enter inserts that instruction below, with its operands
  zeroed, moving on to its first operand: no Insert key needed, which small keyboards lack.
  Delete, or X, removes a row; a branch that pointed at it turns red, pointing at
  nothing, until given a new target. Enter moves to the instruction.
- **On the instruction:** up and down move between operands, which are listed down the
  screen, and left and right change one, the user's choice on 2026-12-08. Numbers are typed
  as numbers, checked as they're typed, red when they can't be encoded. Registers cycle with
  left and right, or by typing the number. Clicking a bit flips it, and the operand, text and hex follow.
  Enter, or Back (Backspace, or B), goes back to the program; Back first erases a digit
  being typed.
- **Its form, above the operands** (the user's design, 2026-12-11): an instruction is
  inserted by its mnemonic, and one with more than one form chosen for writing has a `form`
  row, then a blank one, above its operands, showing which of how many, as `2/4`. Editing,
  and inserting, start on it, the user's choice, and left and right switch forms, keeping each
  operand of the same kind in the same place that fits. The forms are its reference entry's,
  ordered so each step changes one thing: `add` goes x number, x register, w register, w
  number, and `ldp` x offset, x pre, x post, w post, w pre, w offset. While it's chosen, the
  fixed bits, which decide the form, are outlined.
- Undo and redo with Ctrl+Z and Ctrl+Y, each change a small step kept as data, as far back as
  the session goes. Saving on demand, and on leaving the editor.

### The lookup

The user's idea, 2026-12-08: every instruction the editor knows, listed with a line on what
it does, and a page for each with more. Agreed shape:

- One list, by instruction rather than form: `add` once, its page showing both its 64-bit
  and 32-bit forms, each with its bits as boxes. Typing filters it, as the insert list does,
  and Up, Down, Page Up and Page Down move.
- Opened two ways. In the editor, it's the insert list, with each row's line beside it;
  Enter still inserts, and `?` or Y opens the page (built 2026-12-09). From the menu, a Reference item
  shows it with nothing to insert into, so Enter opens the page. Escape goes back.
- A page has what it does, its operands, an example and what it changes, and its bits.

The words are in `editor/src/reference/`, a file for each of the catalogue's eight
categories, ours since Arm's data has none, each entry naming its forms, and a test holding
that every form is in at most one. An alias's entry, such as `cmp`'s, names the real forms it
goes in as instead, which stay its real instruction's.

**A page is what all its forms share, then each form** (the user's design, 2026-12-12, from
their SCRATCH note): a summary, then a "Forms" list with a line for each, a label in plain
words that says what the form is ("x, number", "x, before" for pre-index rather than Arm's
`ADD_64_addsub_imm`), the form written out as an example (`ldp x0, x1, [sp, #16]!`), and a
note on what's particular to it. They're separate pieces of each entry, not a pattern in
prose, so a test holds every form to having its line, and another assembles each example
and checks it decodes as the form beside it. Every entry has them, a single form's too, and
an alias's examples are written as the alias (`cmp x0, #4`). The text isn't limited to one
screen: a page that runs over is split into pages, turned whole, which the user preferred to
scrolling, with the right stick's up and down or the D-pad's left and right, or Page Up,
Page Down, Left and Right, and `1/2` showing there's more. Pages break between paragraphs or
before the forms, never inside a form's line. Forms have a blank line between them where there's room, the user's
choice the same day, unless that would take another page. Later, the editor's form row could show the
same label beside its `2/4`.

### The wheel: inserting with a controller

The user's idea, 2026-12-08: hold the left bumper, tilt the left stick to pick a group of
instructions, tilt the right stick to pick one in it, and release the bumper to insert it,
or press the right bumper, which inserts it and closes the wheel without waiting; B
cancels, so the bumper can be let go with nothing inserted. Below the rings, the chosen
instruction's short description; Y opens its whole page from the reference, a scene on
top of the editor. B or Escape closes the page, the user's distinction of 2026-12-08: B
is a scene saying it's done, from below, where View or Escape pops whatever's on top, from
above, so a page only for reading may close on B while a scene you work in doesn't. Prior art: marking menus
(Kurtenbach and Buxton), Steam's Daisywheel, games' weapon wheels. The aim is the same as
marking menus': a beginner watches the wheel, and with practice the gestures become muscle
memory, done without looking.

- Eight directions a stick, so 64 places. **An instruction's place never moves:** new ones
  go in gaps, never pushing old ones round, or the muscle memory breaks.
- Groups by meaning, with opposites facing each other, such as add and sub left and right,
  ldr and str up and down, so the map can be reasoned about.
- Each stick's last direction past the dead zone is kept, as sticks spring back to the
  middle and people let go of them a moment before the bumper.
- It picks the instruction, not the form: the 64-bit one, the 32-bit one a change away.
- The wheel shows the moment the bumper's held, for now. Marking menus show theirs only
  after a pause, so a quick flick never flashes it; that can come later.
- While the bumper's held, the controller sends no keys, so the stick doesn't move the
  selection and B doesn't leave the editor.
- The lookup could show each instruction's gesture, teaching the wheel as it's used.

The map is `editor/src/wheel.rs`, drafted for the user to rearrange.

### The table: inserting with two buttons

The user's idea, 2026-12-09, as the sticks may get awkward after a while: hold the right
trigger, and every instruction shows in a table, under its group's name, with both its
buttons beside it, the user's choice, and what it does once its group is chosen. The first button picks a
group, and the others fade; the second inserts the instruction, closes the table and starts
on its first operand. Letting go cancels. It's command mode: see "Trigger mode".

| First | Group | A | B | X | Y | Up | Down | Left | Right |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| A | arithmetic | `add` | `sub` | `adds` | `subs` | `mul` | `udiv` | `neg` | `sdiv` |
| B | branch | `bl` | `b` | `b.cond` | `ret` | | | | |
| X | move | `movz` | `movk` | `orr` | `mov` | `adr` | `adrp` | | |
| Y | memory | `ldr` | `str` | `ldp` | `stp` | `ldrb` | `strb` | `ldrh` | `strh` |
| Up | system | `mrs` | `msr` | `svc` | `nop` | `wfi` | `wfe` | | |
| Down | test | `cbz` | `cbnz` | `tbz` | `tbnz` | `cmp` | `cmn` | `tst` | `cset` |
| Left | logic & shifts | `and` | `orr` | `eor` | `mvn` | `lsl` | `lsr` | `asr` | `ror` |
| Right | run | runs | | | | *(paused)* | runs into memory | | *the catalogue* |

- **A code never changes once given,** as on the wheel; new instructions go in the gaps. Two
  buttons of eight have room for 64.
- **Filled out on 2026-12-11,** from 19 instructions to 48, the user's choice of Claude's
  proposal, with no code moved: opposites face each other (`ldrb` and `strb`, `lsl` and `lsr`),
  "test zero" became "test" for the comparisons, and `orr` stays in move as well as logic.
  Left, once kept for commands, became logic and shifts; commands such as undoing go in the
  run group instead.
- **Aliases go in as their real form,** with the alias's fixed parts filled in, starting on the
  first operand they leave free: `cmp` is `subs xzr, x0, x0`, starting on x0. The shifts go in
  with a register for the amount, `lslv` and so on, as a number makes `lsl` a `ubfm` with two
  fields worked out from it, which editing one at a time would break. A row read as an alias
  looks up the alias's page.
- **Eight full groups and what each does don't fit on the screen,** so the table shows every
  group's codes and mnemonics in a grid, and once a group's button is pressed, that group again
  underneath with what each does, as the others fade.
- The wheel stays for now, so the user can compare them, with the instructions it had.

The map is `editor/src/table.rs`.

### The catalogue: every instruction, by category

The user's idea, designed together on 2026-12-11: everything Kitsune can write, not only the
table's hand-picked set, grouped by meaning and reached with codes.

- **Right Right in the table opens it,** with the trigger still held, and Right Right is never
  anything else there. "Runs it" moved from Right Right to Right A to make room.
- **Eight categories, one for each first button:** A arithmetic, B branch (`cbz`, `tbz` and
  the rest among them), X move, Y memory, Up system, Down compare and select, Left logic, and
  Right shifts and bits. They're `editor/src/reference/`'s, a file each.
- **The second button picks an instruction on the category's page,** eight to a page. Right
  Right goes on to the next page and Left Left back, so neither is ever an instruction, and
  the Left and Right categories hold seven a page. A page's codes can't promise to stay put
  the way the table's do, so the catalogue is for finding things, and the table for muscle
  memory.
- **Every instruction in it has a page,** as everywhere, the user's choice: the 81 readable
  mnemonics without one got theirs on 2026-12-11, category by category, in families, as
  `ldur` and its relatives share most of their words.
- **What's offered inserts as itself.** Where all zeros would read as an alias, an
  instruction starts otherwise: `csinc` with a second register of x1, as `csinc x0, x0, x0`
  is `cinc`, and `ubfiz` with a field at bit 4, 8 wide. Seven always read as an alias, such
  as `lslv` as `lsl` and `ubfm` as `ubfx` and the rest, so they have pages but aren't offered.
- **It's the one exception to offering only what's chosen for writing:** the table and the
  keyboard's list, which offers the table's instructions, stay hand-picked, so what a beginner meets still grows, and the catalogue
  is where everything else is.

### Entering numbers with a controller

The user's idea, 2026-12-09: buttons stand for bits, so a hex number needs no keyboard. Each
press or flick is a digit, and since 2026-12-12, the user's redesign, none needs a button held:

| | Up | Down | Left | Right |
| --- | --- | --- | --- | --- |
| A, B, X, Y | A = 0 | B = 1 | X = 2 | Y = 3 |
| D-pad | 4 | 5 | 6 | 7 |
| Right stick, flicked | 8 | 9 | a | b |
| Left stick, flicked | c | d | e | f |

(The buttons go by their letters, not their directions.)

- **The chart is laid out as the controller is,** the user's design: each digit sits where
  its button does, the left stick top left, A, B, X and Y top right, the D-pad and the right
  stick below, and the bumpers along the top.
- **The left bumper erases, then gives up,** which puts the old number back, **and the right
  one finishes.** The triggers do nothing while a number's entered, for now, the user's choice.
  The last digit there's room for finishes by itself.
- A flick counts once until the stick's been back to the middle, so hovering at the edge or
  rolling round isn't several.
- X starts on any operand, registers, shifts and conditions too, as they're all numbers in the
  word: x30 is `1e`. A shift is entered as the amount it's shown as, so 16 is `10`.
- Digits come in from the right, as on a calculator, shown as `0x__fe`, and the instruction and
  its bits follow. A number that doesn't fit is red, and can't be finished.
- Clicking either stick flips the sign of a branch's distance, at any point. Picking the row it
  goes to is still to come, below.
- Left and Right still change a number by a step.
- **There's no cursor.** A number starts empty, closes when it's full and has 7 digits at most, so
  erasing and entering again is as quick as going back.

Before 2026-12-12, a held bumper added 8 to a button's digit, the triggers erased and
finished, and the sticks did what buttons couldn't as easily: the right one entered `f` or
`ff` or filled what was left with `0` or `f`, and the left one added or took away 1. The
user dropped those for the simpler version, to try first.

**Every group goes down, right, left, up, in rising order,** the user's choice later on
2026-12-12, as A, B, X and Y do by where they sit: the D-pad is 4 down, 5 right, 6 left and
7 up, the right stick 8 to b and the left one c to f the same way. So a place means the same
two low bits everywhere, and a group listed with its top button at the top reads in order.

**Decimal mode** (the user's design, 2026-12-12), for a number known in decimal rather than
hex. It starts by pressing the right trigger before any digit; a digit first is hex entry as
above, so the first press chooses. Each right trigger makes room for another hex digit, 2 at
the first, up to as many as the field can hold, and the left trigger takes one back before
any digit is entered. The most the field can hold with that many is shown, in decimal, with
both ends for a signed one. Digits are then entered from the left, the highest place first,
and each button's label is the total the number would be if it were pressed, in decimal: so
anyone can enter any number by pressing, place after place, the biggest label that isn't past
it. A label past the field's limit is greyed and does nothing, as is one that isn't a
multiple the field needs, such as a load's offset of 8s, so what's lit can always go in.
Clicking a stick flips the sign at any point, and the labels follow, the rule then being the
label furthest from 0 that isn't past it. LB erases and RB finishes, as in hex. The chart
keeps the controller's four groups where they sit, each a list of four from up at the top
to down at the bottom, with the label right of its button, and indented by where the button
sits: left least, then up, then down, then right. Each label is its hex digit, as ever; in decimal the digit is
dimmed and the total follows it, the user's choice, so a button is always seen as the same
digit.

Kept simple at first, the user's choice; for later, as big numbers are rare: when every label
starts the same, showing that once in the middle and only the rest on the buttons; and
writing long totals short, as 26K, 14M or 456G.

Later, perhaps: numbers entered before, to use again, the user's idea; and flipping every bit,
by clicking a stick where there's no sign, so that `0x00ff` is `0xff00`.

Any scene can have a number entered: `actions/src/digits.rs` has the buttons,
`actions/src/number.rs` the number, told what fits by whoever wants it, and
`kernel/src/scene/digits_chart.rs` the chart. `editor/src/digits.rs` uses them for operands and
for jumping to an address.

### Typing words with a controller

The user's idea, 2026-12-12, settled the same day after experiments: a word is typed by a few
letters and a wild, then picked from the dictionary's words that fit, by jump code. Taught
in its own lesson, third on the list, since the same day.

- **Eight base letters, `a e i n o r s t`, each on a button and always typed as itself:**
  every vowel but u, and n r s t, "anorst". The vowels a e i o are on A, B, X and Y, and
  the consonants n r s t on the D-pad's down, right, left and up: the user's choice, the
  same day, for one rule, and as words mostly alternate the two, the thumbs mostly take
  turns. A
  wild stands for any other letter, so it never stands for a base letter: that's what keeps
  the lists short. One wild, not two (vowel and consonant), though two scored better: the
  user's call, as a second choice at every wild is more to think about, and the rule should
  be one check, "is it on a button?". Eight, not twelve, as twelve strains what the typist
  has to remember to include.
- **A shift layer, optional, for rescuing,** the user's idea: holding LT puts eight more
  letters on the same buttons, `b c d g k l m p`, and typing one narrows the list to words
  with that letter there, while a wild still stands for it. So forgetting one costs nothing.
  It's for a word that wouldn't otherwise reach the first page: map is 11th as `*a*`, and
  first as `map`. It began as the rarest letters, `bjkvwxyz`, meant to rescue odd words such
  as jazz; the search below found the words that need rescuing are mostly everyday ones
  stuck behind look-alikes (box, lady, map, milk), told apart by the middle letters. Rarer
  letters are for the wild menu, in "The word editor", the user's call.
- **First measured** by `tools/experiments/word_entry.py` and `word_shift.py`, over the 46,717
  commonest words of the OpenSubtitles list, weighted by use, with the word's place in its
  list, commonest first: the base letters put the word first 86.6% of the time and in the
  top 4 97.6%. A rare layer typed always makes that about 91% and 99%; typed half the time,
  89% and 98%. A layer of mid-frequency letters (`bcdfglmp`) scored 97.7% but is in effect a
  sixteen-letter keyboard, chosen on nearly every word, so it was set aside. Its base letters,
  `aehnorst`, were found by a smaller search, which swapped the commoner `i` for `r`. Short look-alikes, as cat, cot
  and cut, stay the weak spot, which picking by jump code covers.
- **Chosen by a thorough search,** the user's request, on 2026-12-12, in
  `tools/experiments/letter_search`, after reading how ambiguous keyboards are designed
  (Lesher, Moulton and Higginbotham; MacKenzie's keystrokes per character; Gong and
  Tarasewich on layouts easy to remember). It simulates typing every word of the dictionary
  as the Pi lists them, counting every press, picks and page turns included, weighted by
  use on wordfreq, and checks the ranking on OpenSubtitles and Norvig's web counts, which it
  wasn't chosen on. All 1,562,275 base sets: the best are within noise of each other, by
  resampling the words a thousand times, and all are four vowels and four consonants. The
  user chose `aeinorst` from them for its rule and its sound, tied with the top one,
  `aeilorst`, about 1.105 presses a letter; the earlier `aehnorst`, 15th, wasn't measurably
  worse. All five vowels and r s t was measurably worse. Then every shift layer for it: as
  a rescue, typed only on the 1% of words by use that never reach the first page, the best
  bring about 85% of them onto it, as `bcdgklmp` does, where `bjkvwxyz` brought 52%. Typed
  always, the best layer would be another keyboard of common letters, 15% fewer presses,
  which was set aside again.
- **The buttons:** the letters in order on A, B, X, Y, then the D-pad's down, right, left and
  up, as digits 0 to 7 are, the user's choice. Holding LT gives the shifted ones. RB is the wild,
  opposite LB, which erases, so one grows the word and the other shrinks it: the user's
  choice, after a first try with them the other way round. A keyboard types the letters themselves, and `*` for a wild.
- **Picking** is by holding RT, the user's choice: a code shows by each word, as in select
  mode, and the chart's button pictures hide meanwhile, so each button shows only once, by
  the word it picks; the letters stay. A keyboard's Enter
  lists the words to pick with Up, Down and Enter.
- **More than a page of words** turns with the right stick, the user's idea: up and down by a
  page, left and right to the first and last, RT held or not. "page 2/63" shows below the
  words, and the page goes back to the first whenever the word typed changes.
- **The chart** is laid out as the digits chart is, the user's choice: the D-pad's four, then
  the face buttons' to their right, each from up to down, indented by where the button sits.
- **Longer words follow,** the user's idea: after the words it could be, those it could be
  the start of, commonest first, their untyped part dimmer, so `*ro*r` offers "program"
  before it's all typed. Whole ones always come first, so a short word typed in full is
  never pushed down. The count says both, on two short lines above the list, "13 exact" and
  "487 longer", the user's choice, to keep the widget narrow.
- **The chart shows one set of letters at a time,** the user's choice: the base ones, or the
  shifted ones while LT is held, as they're what the buttons type then. (It first showed both,
  lighting whichever LT gave.)
- **The words lesson** (the user's design, 2026-12-12), "Typing words", third, after numbers:
  Aki coaches six words a press at a time, each showing one thing more: "one", base letters;
  "the", the wild; "camp", turning to the second page; "map", LT's letters rescuing a word
  further down; "program", picked before it's all typed (`levels::spell`); and her own name,
  "aki", which the dictionary hasn't got, its k spelled from the wild menu on held RB by its
  code and the word picked as typed, the user's ask, added 2026-12-12. On that step the
  menu is nine characters a row, to stay left of her; it covers her bubble while it's open,
  and she's drawn again whole when it closes. Lessons never list the user's own words. She names the
  next letter's button, shifted letters with LT only on the step for them, as they're for
  rescuing, the wild otherwise, or says to erase a wrong letter, then
  which code picks it. Then three on your own, each longer, from a few picked at random. The
  words she names are in quotes, the user's ask, so `Type "the".` reads as a sentence. Each
  word was checked against the dictionary as she coaches it: first in its list, but "camp",
  14th. A wrong pick says what was picked and starts the
  word again. Its dictionary is the TaigaFS file `words`, which
  `tools/experiments/make_words.py` makes and `cargo upload file words --replace` puts on
  the card; it's read into a megabyte of RAM of its own at 0x1480_0000, as the kernel's file
  has no room, once a boot, so a new one needs a reboot.
- **The dictionary** is 50,000 words in wordfreq's order, a blend of written and spoken
  English, keeping only those the SCOWL spelling list accepts, at size 60 with names and
  abbreviations: the user's choice, 2026-12-12. It was the OpenSubtitles list before, which is
  spoken English: "you" before "the", subtitle OCR errors such as "couid", words run together
  such as "areyou", TV characters' names, and none of "url", "pdf" or "screenshot".
- **Still open:** where it's used first, such as renaming programs.

### The word editor

The user's idea, designed together on 2026-12-12, so word typing has somewhere to be used
freely now the lesson is formal. Not a text editor: a document is **a list of words**, with
the spaces between them added automatically, and the cursor moves by word, not character.
That's the "no text editors" principle applied to prose. Being built a slice at a time,
from 2026-12-12: so far the list, moving mode, and word entry.

- **Where:** "Word editor" on the Menu, beside the Assembly editor, opening a list of
  documents built like the Programs list: New document first, automatic names, X then A
  deletes. Each is a TaigaFS file ending `.txt`. It is the Programs list, given a kind
  (`editor::programs::Kind`), without the examples column.
- **A document** is a list of words, each its letters and a case: lower, Capitalized or UPPER.
  On the card it's **plain text**, the user's choice for portability: the words with their
  case, one space between. Loading splits on spaces, and keeps as written anything it can't
  make, such as mixed case or a PC's punctuation, shown but not editable by letter, so a file
  edited elsewhere loses nothing but runs of spaces, which become one. A file's line breaks
  are kept and shown, a piece of their own (`document`); typing them comes with paragraphs.
- **Two modes,** the user's framing. **Moving mode** is the base, where no button types, so
  the usual conventions hold: the D-pad moves by word (left, right) and line (up, down),
  repeating when held; holding LT gives select-mode codes on the lines, then, still held, on
  the chosen line's words, with Up Up and Down Down to the start and end; B goes back out.
  The cursor sits on a word, highlighted. A word's code goes just before it, covering the
  end of the word before rather than its own start, the user's choice, as a word's start is
  what's read; the line's first goes in the margin, where the lines' codes are. Built in
  `document::moving`, but for repeating when held. Up and Down go to the word on the next
  line with any that starts at or before the selected one's column, else its first. **Word entry** is the typing bindings exactly as in
  "Typing words with a controller", so the lesson teaches it.
- **Inserting, replacing, deleting,** in moving mode: A opens entry after the selected word,
  X before it (vim's `a` and `i`), Y replaces it, the word picked keeping its case, and LB
  deletes it at once, as LB erases a letter in entry; a word is cheap to retype, and undo
  can come later. In entry, picking inserts the word and stays in entry with it selected,
  so a sentence is word, pick, word, pick; LB with nothing typed erases the word before; and
  **the Menu button leaves entry**, the one button free there. The user's call: try Menu and
  see how it feels. Built 2026-12-12: the next word goes after the one picked, and an accent
  bar between two words shows where; after the selected word, LB takes that word, before
  or in place of it, the one before it.
- **The wild menu,** the user's design: tapping RB alone is the wild, as now, but holding it
  fills the screen with every character, letters, digits and punctuation, in reading order
  under plain headings, each with its whole code beside it in button pictures, as the
  instruction table has: find the character, tap, tap. Keep RB held to type more; let go to
  close. That spells words the dictionary hasn't got, as "kitsune" or most names, and a word
  with no bare wilds left can be picked as typed. All 68 printable ASCII characters but
  space and uppercase: 63 on two-press codes, in reading order, so `a` is A A and `b` A B,
  and the 64th, Right Right, a prefix for three-press codes, the user's idea, for the five
  rarest, `` | ^ ~ ` \ ``, with three left for characters beyond ASCII once the font has
  them. Codes stop at two buttons in `actions/src/codes.rs` today, so three need adding.
  Punctuation typed sticks to its word, as `end.`, which plain text keeps as it is.
  Built 2026-12-12, in `actions::wild` and `scene/wild_menu.rs`, with three changes made
  while building it: `*` isn't in the menu, as typed it's the wild, so there are 62 on
  two buttons, Right Left is free, and the rarest five follow Right Right; the menu shows
  only once RB's been held a quarter of a second, so a tap doesn't flash it up; and each
  character comes before its code, as with the code first, `AA a AB b`, they paired up
  wrongly by eye. Lessons keep plain letters: only the word editor's entry has the menu.
- **Capitalization:** in moving mode, RB cycles the selected word lower, Capitalized, UPPER;
  in entry RB stays the wild. The document's first word and any after `.`, `?` or `!` are
  capitalized automatically, as phones do, on from the start, the user's call, to try; RB
  overrides it, and it can be switched off. Built 2026-12-12 in `document::case`, but for the
  switch: a word put after `.`, `?` or `!`, closing quotes and brackets aside, or first in
  the document, is capitalized, a line break alone not counting; a replacement keeps the
  old word's case; a word of one letter cycles only lower and capital; and a word kept as
  it was loaded, such as "iPhone", goes to lower case first.
- **A keyboard** types every letter exactly, so it needs no wild menu. In moving mode the
  arrows move, PageUp and PageDown go a screen, Home and End to the start and end, typing a
  letter opens entry after the selected word with that letter in it, Insert opens it before,
  F2 replaces, Delete or Backspace deletes, Shift+F3 cycles case (Word's shortcut), and
  Escape goes back. In entry, Space picks the word exactly as typed, Enter lists the words
  as now, Backspace erases a letter or, with none, the word before, and Escape leaves.
  Insert, F2 and F3 aren't in the key table yet, and plain F3 will do if Shift doesn't reach it.
  Built 2026-12-12: Insert, F2 and F3 are keys now, giving `Action::Insert`, `Edit` and
  `ChangeCase`, and F3 is plain, as keys carry no Shift. Delete and Backspace are the same
  actions as a controller's X and B, so in moving mode the editor asks which device was
  last used to tell deleting from before and back. Escape leaving entry rather than the
  editor needed the main loop to let a scene keep Leave, which the word editor does while
  in entry, so a tap of View goes back to moving there too. A capital typed goes in as
  lower case, the word's case being the document's. And the typing panel shows a
  keyboard's keys in place of the controller's chart while a keyboard's in use, in lessons too.
- **The user's own words,** as T9 kept, built 2026-12-12: each word picked in the editor
  that neither the dictionary nor the user's list has goes into the TaigaFS file
  `user-words`, without the punctuation around it, the user's call, and one with no letters,
  as "42", not at all. They come first, the user's call too: their whole matches before the
  dictionary's, and their longer ones before its longer ones, so a word typed whole is never
  behind a longer one. A word only leaves the list when the user takes it out, through a
  list of their words still to come, the user's call. Lessons don't list them.
- **Paused, 2026-12-12, the user's call:** all word editor work, with these two designs
  talked through and left open, to come back to:
  - **Punctuation as pieces of its own,** the user's idea, to come first. A mark isn't stuck
    to a word, as `end.` is today, but a piece of the document like a word, with its own rule
    for spaces either side. Proposed, borrowing the Moses detokenizer's rules, which solve the
    same problem in machine translation: joined to the word before, `. , ! ? ; : % ) ] }`; to
    the word after, `( [ { $ #`; on both sides, `- / ' @ _`, so "don", `'`, "t" makes don't
    and "well", `-`, "known" well-known, as the dictionary has no word with `'` or `-` in it;
    `"` alternating, an opening one spaced before and a closing one after, as the user put it;
    the rest, `& + = < > * ^ ~ |`, spaced like words. The apostrophe would then never be a
    single quote. Still open: whether the user agrees with the sets; loading, which would
    split marks off a word's ends but keep those inside it, as `3.14` and `e-mail`, so plain
    text still round-trips; whether picking a typed word splits its marks off, and whether a
    mark alone picks at once; and `case::starts_sentence` reading the piece before rather
    than the word's last character.
  - **Button pictures in documents,** the user's idea: the wild menu inserts a code such as
    `{RB}` whole, saved as that text, as Aki's lines are, and shown as its picture, two cells
    wide. It would be a piece of its own too, left alone by case and never a user word, so
    it waits on the punctuation work. The wild menu has one two-button code free, Right
    Left, to open a group of buttons. Then either A, press the button itself, which reaches
    13 of the 17 (not RB, held for the menu, View, the system's, or Pad, not one button), or
    B, two more buttons from a chart, as every other code. A was recommended; open: which,
    and how RB, View and Pad are reached under A.
- **Later:** paragraph breaks and how punctuation shows; the editor remembering which words
  are capitalized, such as names, which the dictionary has in lowercase; characters beyond ASCII; and
  telling the D-pad's pictures apart in codes, which are hard to read two or three at a time
  (also, rows of 8 in the grid would make a row one first button).

### Branches, names and notes

- A branch's distance is in hex, as addresses are, and the address it lands on follows it, as
  `b #-0xc -> 0000`: the user's question, 2026-12-09. One that lands outside the program shows
  that in red. Other numbers stay decimal. The rest of this list isn't built yet.
- A short branch with no name to show gets an arrow drawn in the right margin, from its row to
  where it lands: the user's idea, 2026-12-09. There are 12 columns free there, after the hex.
- A branch's target is picked, not typed: on its offset, Enter switches to choosing a row,
  and the offset is worked out and kept as a link, recalculated as rows come and go. A raw
  offset can still be typed, with no link, which a level can use to show what inserting a
  row does to it. A branch outside the program, or at a deleted row, shows red.
- A row can have a name, such as `loop`, unique in the program, of letters, digits and `_`.
  Branches show their target's name in place of its address, as `b #-0x8 -> loop`: the name
  for people, the number for what the bytes hold.
- A row can have a one-line note, shown where there's no name, and in full on the right.
- Tab moves into the selected row's name and note, where typing is text; Enter or Escape
  leaves.

### The first version

One program, in memory; every form the encoder knows, inserted and edited; both views;
clicking bits, typing numbers, picking registers; deleting; undo and redo; branches linked
by picking, with arrows; names and notes; a description of each instruction; running, in
Den, below. Waiting: copy and paste; anything above assembly.

Saving came forward once TaigaFS was on the card, the user's choice on 2026-12-08: the one
program is the file `program`, loaded when the editor opens and saved when it closes, if it
changed. Its format is `KITSPRG\0`, a version, a count, then the words, all little-endian;
the people layer will follow the words in a later version.

**More than one program** came on 2026-12-09, the user's choices throughout. A Programs
list sits between the Menu and the editor (`editor/src/programs.rs`, host-tested, and
`kernel/src/scene/programs.rs`):
- "New program" comes first; then each program, a TaigaFS file whose name ends in `.prg`,
  shown without it, in natural order, so `program-10` follows `program-9`.
- Confirm opens one. A new one is named `program-` and one past the highest number there,
  and is saved empty at once, so it stays listed even if left empty. Renaming comes later:
  typed on a keyboard first, then an on-screen keyboard for the controller.
- Delete (X) asks first, on the help line, and only a confirm (Enter or A) after it
  deletes; anything else keeps the program, so a double tap of X deletes nothing.
- Back returns to the Menu. Coming back from the editor selects the program just edited.
- **Examples** came on 2026-12-10, in a column on the right, the user's choice, from
  `editor/src/examples.rs`: Right goes there and Left back. Opening one opens the example itself,
  and only once it's changed, when it's next saved, on leaving or before running, is a copy
  saved, under its name or with the first number from 2 that's free, such as `add-2`, which
  later saves go to: the user's ask, so looking at or running one leaves nothing behind
  (`editor/src/source.rs`). Back at the list, opening the example again starts afresh. Each is small and shows one idea for running: adding, copying,
  building a 32-bit number, memory, counting both ways with the flags, calls, the stack, a
  program that never stops, and one that's stopped for reading the kernel's memory. The
  editor has no register-to-register `add` yet, which rules out such as Fibonacci.
- **The left trigger opens anything on the list**, also 2026-12-10, the user's ask. Each row
  showing has a code, in place of the pointer: the user's programs have A, B, X or Y second,
  as the editor's rows do, and the examples a direction. A code opens what it picks, as the
  Menu's do, since choosing closes a menu at once.
- The one program from before, the file `program`, is renamed `program.prg` the first time
  the list is shown. The ending is how the list tells programs from other files "for now";
  `KITSPRG` is still checked on opening.

Built so far, on 2026-12-08, the first slice: the logic in the `editor` crate, host-tested
with made-up keys, and the screen in `kernel/src/scene/assembly.rs`. Choices made while
building it:

- A new instruction is its form's fixed bits, every operand zero, which every form decodes
  back as itself; a test holds that.
- A typed number goes into the word on every key while it fits, and stays shown in red,
  with the word unchanged, while it doesn't. Up and Down drop what was typed, and wrap
  registers, shift types and conditions round; other numbers stop at their ends.
- The whole screen is redrawn after a key that changes something, which the flip keeps
  tear-free.

## Running what's built: Den, Outings and Wild

Five stages, fastest to most real, each with a little less help, named for how fox cubs grow
up: Kitsune is the parent taking the young OS on outings, then sending it off into the wild.
Each runs the same code; levels say which they use. Outings carry a warning before going: no
guardrails, no warranty.

1. **Den.** The learner's code runs in user mode, EL0, under Kitsune at EL1, with its own
   page table, so a stray access traps and Kitsune shows what happened and carries on; a hang
   is stopped on a time limit or Escape. Devices are virtual, by trap-and-emulate, as KVM
   does: their pages are left unmapped, and Kitsune carries out each access, such as a
   virtual UART shown in a terminal panel. **Even the GPIO is** (built 2026-12-13,
   `den::gpio`), rather than mapped straight in as first planned: its registers hold the
   serial and JTAG pins' functions too, so one wrong write to `GPFSEL1` would take serial
   away. A program sees it at its real address, `0xfe200000`, and only the activity LED
   reaches the hardware, held as the program left it until another starts or its level is
   left, in place of the heartbeat's blinking. The access is read from the instruction,
   `den::device`, not `ESR_EL1`, which ARMv8.0 only promises to describe for an abort taken
   to EL2: one register loaded or stored, in any addressing form but a pair's, and only 32
   bits wide for the GPIO, as its registers are. Setting and clearing change a pin's latch
   whatever its function, as the datasheet says, so a pin set and then made an output lights. `svc` reaches Kitsune's services, itself a level on system
   calls. A Den level can be shown a mini framebuffer that Kitsune draws for it each frame,
   a good first "hello world".
   - **Cores**, numbered 0 to 3: Kitsune moves itself to core 3 at boot, routing its devices
     and their interrupts there, so a level's code always starts on core 0, the boot core,
     as it would on bare metal, and may wake cores 1 and 2. Least surprise. Each level core
     runs a small Kitsune stub at EL1, its vectors and page table, which passes traps to core
     3 over the message ring `multicore.md` plans. Kitsune stays live throughout and stops a
     level by interrupting its cores. Until multicore exists, Den levels time-slice with
     Kitsune on core 0, driven by its timer tick. `cargo pi` would then work on core 3.
   - **Built first,** on 2026-12-10, rather than Hunt, as this was first planned: Hunt takes
     about 7 s each way, and has nothing to show for a program that only uses registers.
     Menu, a controller's start button, or F5 runs the editor's program, saving it first. It's
     at address 0, so its rows' addresses are the ones it runs at, and it has 16 KB of its own
     at `0x8000`, with the stack pointer at the top. The panel then shows why it stopped, and
     every register, with those that changed standing out; the row it stopped on is selected.
     Running past the last row, returning, and any `svc` all finish it. It runs at full speed
     until it stops or B or Backspace stops it, with no time limit, as Kitsune stays live.
     **One instruction at a time** since 2026-12-11, with the CPU's own single step: Right Up
     on the RT table starts the program paused, before its first instruction. A (or Enter)
     runs one instruction, the row about to run selected and the registers that step changed
     standing out; Menu (or F5) carries on at full speed, and B (or Backspace) stops it. A
     step onto the end finishes it. For levels, so Aki can show where a program went wrong.
     Next, output, and the devices above.
2. **Outings**, round trips: the learner's code has the chip to itself and always gets back.
   - **Emerge:** a warm start, with a return hook left in memory: a few instructions at a
     fixed address that copy a pristine Kitsune back to `0x80000` and start it, as
     `cargo pi` does from outside, back in about a second. The copy is checked with the
     integrity sums first, falling back to the watchdog if damaged, and any other cores the
     level woke must say they're parked first.
   - **Weaned:** a warm start, fully clean, with no hook. Kitsune undoes its own setup (USB,
     Ethernet, PCIe, interrupts, timers, the display handed back to the firmware, the MMU and
     caches), returns to EL2 through a stub kept from boot, and jumps to the code. Back
     through the watchdog, armed for up to about 15 s, or by power, about 7 s either way.
   - **Hunt:** a real cold boot. Kitsune writes the code to a file on the card, sets the
     firmware's trial-boot flag and reboots, so every device is in its true power-on state.
     Back through the watchdog, armed by a few instructions before the learner's code, by
     the learner's own code, or by power, as a trial boot happens once. Mostly proven already
     ("Trial boots work on this Pi" in `hardware-notes.md`).
3. **Wild.** The learner's image is written to a file and `config.txt` points at it, so the
   Pi boots their OS from then on: an `exec` for operating systems. Getting back is their
   job, or editing the card in a PC. Needs the one deliberate exception to Kitsune refusing
   to write `config.txt`, behind a "permanent until you change it" warning. The end of the
   course.

Names kept for later: Sudachi (巣立ち, leaving the nest), Earth (the British word for a fox's
den), Territory, Kyūbi (the nine-tailed fox, perhaps for a ninth tail), Disperse, and
Mousing, the cubs' pounce, for an early level. A level can teach "hosted" and
"freestanding", the C standard's terms, as the real words behind Den and the rest.

## Files

Decided 2026-12-08: **our own flat filesystem**, named **TaigaFS** by the user the same day,
after Taiga, the "palmtop tiger" of *Toradora!*: tiny like the filesystem, and a tiger beside
the fox; spelled Taiga, as "tiger" alone wouldn't bring her to mind. It's one level, on a **partition of its own** with
type `0x7F`, set aside for alternative OS development, which **the kernel adds to the MBR
itself**, writing only that 16-byte entry and reading it back: the user's choice, as nothing on
the card needs keeping yet, and a mistake means reflashing. Inside, a header with a magic
number and a version, a fixed table of entries (name, start, length), and files stored
contiguously. Saving writes the new version somewhere free and then switches its entry, so a
power cut never loses the old one. Small enough to host-test fully and to teach as a level.
The format is in the `taigafs` crate, since 2026-12-08: 512-byte blocks, a header block, the
table, of 32-byte entries (a name of up to 24 printable ASCII bytes, a first block and a
length), 16 to a block, then files; switching an entry rewrites only the table block holding
it. **The header says how many blocks the table takes,** chosen when formatting, the user's
idea on 2026-12-08, as 64 entries was too few: the card's has 1,024, in 32 KB. It can't grow
once files follow it, so it's made big instead. The kernel keeps the whole table in memory,
with no allocator, so `taigafs` caps it at 1,024. That's still version 1, as nothing before it
was released; the one volume of the earlier layout, on the Pi's card, was reformatted by a
throwaway kernel, and the images moved in again.
Seeing files on a PC doesn't matter yet; FAT32 writing, on a data partition of its own, can
come when it does (`embedded-sdmmc` is prior art). LittleFS is prior art for surviving power
loss.

Where it goes, decided by the user on 2026-12-08: the space after the boot partition is split
in half, the first half kept for that FAT32 data partition and TaigaFS taking the second, to
grow over the whole card later. On the Pi's card that's 14.8 GiB from block 31,531,008, added
and formatted the same day. Files read from raw sectors move in: the images did, as the file
`images`, so the raw image area at 5 GiB, inside the half kept for FAT32, is no longer needed.

## Controllers

Decided 2026-12-08, wired first, Bluetooth later. The user's controller is `045e:0b12`, an
Xbox Series X|S, which speaks Microsoft's GIP (class 255, subclass 71, protocol 208): it's
silent until the host sends a "power on" packet, and sometimes more setup, which Linux's
`xpad` lists per model, so our USB code needs to send on an interrupt OUT endpoint. Order,
after the scenes exist: GIP, for this controller; then generic HID gamepads, the real
standard, read from the report descriptor as `hid_report` reads mice, though which button is
"A" varies by model (SDL's `gamecontrollerdb` is prior art for that); then XInput, the Xbox
360 protocol many third-party pads speak, the easiest. All feed the same input events.

Its buttons, decided with the user 2026-12-08: the D-pad and left stick are the arrows, A
is Enter, Menu runs a program in the editor (F5 on a keyboard; until 2026-12-10 it was
Enter too), **B is Back, one step back but never out of a scene,** as it's pressed
without thinking, and X deletes. **View leaves a scene,** popping to the
one below, with a tap, as Escape on a keyboard does, and is the system button, below. At
first it took a 1.5 s hold, with a bar filling in the bottom right corner, which the user
dropped on 2026-12-09 after playing with it, keeping the bar (`kernel/src/scene/hold_bar.rs`)
for something else later.
**Scenes respond to actions, not keys or buttons,** the user's choice on 2026-12-09, as
Godot's input map does: the `actions` crate maps each device to them, and a test checks
every action has a way on both, for parity. Escape is Leave and Backspace is Back, as the
user chose; `?` and Y look an instruction up; the right stick does Home and End (left,
right) and Page Up and Page Down (up, down), outside the wheel. Not the
Xbox button: pressing it turns the controller on, and holding it turns it off. In the
editor, the left bumper opens the wheel, as above.

### Instructions follow the device last used

The user's idea, built 2026-12-09, as games do: the last press, on a controller or a keyboard,
decides which one instructions are written for, everywhere at once. "A picks" becomes "Enter
picks", in Aki's welcome and in every help line, and the screen changes as soon as the other
device is used. `actions/src/device.rs` holds which.

- **A controller until something's pressed,** as Kitsune OS is controller first. The press that
  goes on from the Title screen is usually what decides it.
- **Never both on one screen,** the user's rule, so help lines are shorter too. The system
  button counts from when it's pressed, so its panel never sits beside a keyboard's help.
  **But the Title screen shows both** (the user's, 2026-12-11): nobody has touched either
  device yet, and someone with only one would be stranded by a prompt for the other.
- A stick counts once it's leaned far enough to do something, so one resting off centre
  doesn't take over. Typing over serial or the page is a keyboard. The mouse changes nothing
  yet, as no scene uses it with instructions.

### View: the system button

The user's idea, decided together and built on 2026-12-09: `actions/src/system.rs` is its
logic, and `kernel/src/scene/system_panel.rs` what it shows. Scenes, and later scenes on top of scenes, can map every other
button as they like, because View always means the same. **Tapping View gets you out of
where you are; holding it starts getting you out of trouble.** No scene or game can map it.
Only the user can, as everything can be changed, but it resists the most: for now, by
changing the code. "System button" is the role, the user's name for it, as the system is the
operating system's root, and View what has it by default.

**Names, settled 2026-12-13:** the **system button** and the **system menu**, what holding it
shows, are the canonical names. View button, view menu and system panel mean the same and
are fine said aloud, but the docs and on-screen text use the canonical two. The code still
says `system_panel`.

- **A tap leaves the scene,** when it's let go rather than when it's pressed, to tell it from
  a hold.
- **Holding it does nothing by itself but show help,** the system's shortcuts, as Ubuntu did
  for a held Super key. Letting go then does nothing either, so a press regretted partway
  is cancelled by holding on. One delay does both, so if the help shows, letting go does
  nothing. Half a second (`TAP_MICROSECONDS`), which the user tried and kept. The help says
  what a tap does too.
- **No double tap.** Someone closing two scenes would find they'd closed everything.
- **View and then a trigger locks a system mode** (only the right trigger's since
  2026-12-11; see the next section). With View held, hold a trigger, and View can be let go: the mode lasts until something's chosen or the trigger is let go. That
  leaves both thumbs free for codes, where holding View would tie up the left one. The left
  trigger selects and the right trigger acts, the convention inside scenes too, but here for
  the whole system. It needn't wait for the help, and it cancels the tap. The trigger has to
  be pressed after View, so one already held in a game doesn't count.
- **The first version had three options:** on the left trigger, A for the main menu and X for
  diagnostics, the checks; on the right, where the more critical things go, Y to restart,
  asking first. The left trigger's went on 2026-12-11, for the face buttons below. Changing
  which buttons trigger mode's codes use doesn't change these.
- Later, once there's something for them to do: resetting the controller's settings, a
  scene's next controller layout, closing a program, powering off, and perhaps a third mode
  on both triggers for the most critical things.
- **The scene waits while the system menu shows,** and choosing something, "no" included, closes it
  at once, though the trigger's still held. An open wheel closes with nothing inserted, and restarting saves the editor's program.
- **The kernel handles it before any scene,** which gets no input meanwhile, as Ctrl+Alt+Del
  is Windows's own. It can't rescue a hung scene while the controller is read by the same
  loop that runs scenes.

#### Teaching it, and help where you are

Agreed with the user and built on 2026-12-11; it replaced the left trigger's mode above. The
system button is the one thing everyone must learn, so it's the first thing they do.
`actions/src/system_key.rs` is Esc's logic, `kernel/src/scene/about.rs` gathers what each
scene says about itself, and `kernel/src/scene/explain.rs` is Aki explaining.

- **The Title screen says "Hold {View} or Esc to begin",** both always: see "Instructions
  follow the device last used". Nothing else goes on, and a tap does nothing there. Holding
  shows the system menu, whose help there is the most important anywhere: whenever you don't know
  what to do, hold {View}; {A} takes you home. The prompt's button picture throbs with its
  words.
- **With View held, the face buttons act at once,** as only the right thumb is needed: A goes
  home, to the main menu, and X to the Playground, in place of the checks, which stay on the
  Menu. B is free. They needn't wait for the help, and cancel the tap, as anything else
  pressed does, showing the help at once. The left trigger's
  mode goes, as it would only repeat them. Restart stays behind the right trigger, then Y,
  asking first.
- **The system menu helps with the scene you're in:** a line or two for it above the shortcuts,
  and View then Y has Aki explain it at length in her bubble, as in the levels, until A or B.
  Each scene keeps its own short and long text beside its code, `ABOUT` and `EXPLAINED`, and
  one without a long one doesn't offer Y. First: short help everywhere, long for the editor,
  the Playground and the Levels, which a level shares.
- **On a keyboard, Esc is the system button:** a tap leaves, a hold shows the system menu, and with
  it held, letters to remember rather than the controller's buttons' keys: H home, P the
  Playground, ? Aki explains, R restart, asking Enter or Backspace while Esc is held. The system menu
  shows keys then. Only a USB keyboard says when a key is let go, so the keys from serial
  and the network are taps.
- **View then LT opens the system menu's settings page** (the user's direction, built
  2026-12-13), the same in every scene; only the system menu's first page changes with the
  scene, and even that has parts in common. Wi-Fi is its first setting, on A: see "Wi-Fi
  settings". Esc then M was the keyboard's way, but the settings page would be a second step
  that Esc's letters don't have, so for now Esc then W opens Wi-Fi itself.

Why View: games use it little, nearly every controller has one, if called Select or Back, and
RetroPie does the same with Select. Not the Xbox button, as holding it turns the controller
off. Not a sequence like Ctrl+Alt+Del, whose first buttons would act before it was complete.

### Trigger mode: going straight to anything on the screen

The user's idea, designed together on 2026-12-09, and built for the Menu the same day, on the
left trigger, as **select mode**, for things on the screen. The right trigger's is **command
mode**, for what can be done, which in the editor is inserting: see "The table".
`actions/src/codes.rs` is the logic of both. Hold the trigger button,
and everything on the screen that can be triggered shows a short **code**, a sequence of
buttons, beside it. Press the code to trigger that thing, without moving to it step by step.
Let go, and up, down, left and right work as before. Prior art: Vim's EasyMotion and the Vimium
browser extension, which do this with letters.

- **Words:** the whole sequence is a code, and each step of it a button, or a key on a
  keyboard. "Trigger button" is the role, and the left trigger what has it by default.
- **Triggering is the event; what it does is up to the thing triggered,** as with a game
  engine's triggers. If there are several things you could do with it, it becomes selected:
  a row of a program, which can then be opened, deleted or looked up. If there's only one,
  that's done: an action in a list runs. Anything destructive, or hard to undo, still asks
  first. So trigger mode only reports which thing was triggered, and the scene decides.
- **Letting go cancels.** B can't, as it's one of the codes' buttons. Triggering something
  closes it at once, and the trigger must be pulled again to open it.
- **Nothing else works while it's open,** but for the system button, the user's choice after
  trying it: there's no need to move the selection then.
- **On the Menu,** A, B, X, Y and Up are its items from the top, and pressing one opens it.
  Restart is only chosen, with A then doing it, so one wrong button can't restart. The codes
  take the place of the fox emblem that points at the chosen item, which is back once it
  closes, the user's choice for a cleaner look.
- **On the editor's rows,** the codes take the place of the addresses, and pressing one selects
  its row, from whatever was being edited. Four rows share a first button, going A, B, X, Y, then
  the D-pad's up, down, left and right, and A, B, X or Y is always the second, as in the table.
  `editor/src/rows.rs` has them.
- **A direction twice goes further than the screen,** the user's idea: Up Up to the program's
  start, Down Down to its end, and Right Right to **jump to** an address, entered in hex as
  numbers are. No row's code ends in a direction, so these never clash. Any byte of an
  instruction finds it, there's only room for as many digits as the program's addresses need,
  and an address past the end is red. Left Left is free in the editor. In the memory viewer
  it lists named places, the user's idea on 2026-12-11; later, the addresses jumped to before
  can join them, their codes ending in a direction.
- **A code belongs to a place on the screen and never moves,** as on the wheel, so it can
  become muscle memory.
- Codes are drawn as pictures of the buttons, made by `scripts/make-buttons.py`, and those
  that no longer match fade after each press.
- **Hints name buttons by their pictures, not words,** as games do, the user's ask on
  2026-12-11: `{B} back   hold {LT} to pick one`. A code in braces is a picture, `{{` and
  `}}` are braces, and a code with no picture shows as written, which a test keeps out of
  the kernel's strings. Codes, rather than Unicode emoji, which would need UTF-8 and a colour
  font for the same few symbols: `text_layout::pictures`. Keyboard hints stay words for
  now; key caps could be pictures the same way.
- **Where there's no room for whole codes, show only the next button or two,** the user's
  idea: each press moves every code still matching along to its next button. The codes and
  the number of presses stay the same; only reading ahead is lost.
- With A, B, X and Y, three presses reach 64 things; with the D-pad too, two do. The editor
  shows 32 rows.

Later: choosing
which buttons codes use, fewer for a beginner and more, such as the shoulder buttons, for an
expert; a toggle in place of holding; other scenes; and the same on a keyboard, with keys in
the codes, whose trigger key isn't chosen yet.

### Conventions that have formed

The user's ask, 2026-12-11: what the screens so far have in common, written down so the next
one starts from it. Precedent, not rule: follow it where a screen fits it, and say so where
it doesn't.

**The left trigger: places on the screen**

- **LT goes to places; RT does things.** Select mode and command mode, above.
- **Codes take the place of the pointer, in a space kept for them,** so holding LT moves
  nothing: the Menu's fox emblem, the editor's addresses, the Programs list's `>` (made
  permanent there on 2026-12-10, after names shifting was a distraction).
- **Rows: four to a first button,** A, B, X, Y, then Up, Down, Left, Right, with A, B, X or Y
  second, so 32 rows, as many as a screen shows. Only rows on the screen have codes.
- **The second button tells kinds apart.** Where one screen has two lists, the main one ends
  in A, B, X or Y and the other in a direction: the Programs list's examples.
- **A direction twice goes beyond the screen:** Up Up to the start, Down Down to the end,
  Right Right to go to an address. The editor's, reused by the memory viewer. Left Left lists
  named places to go, in the memory viewer only so far: the opener hands them over, taking
  each address from the thing itself, so they follow the kernel from build to build.
- **Triggering does the obvious thing.** With one thing to do, it's done (the Menu's items, a
  program on the list opens); with several, it's selected (the editor's rows); destructive
  things still ask.
- **Finer places take a second stage, while LT is still held:** a row's code, then codes for
  what's in the row, drawn underneath so they're pressed top to bottom, a stacked code's
  first button nearest its target. One button each when there are 8 or fewer. The memory
  viewer's bytes.
- **Close is enough.** Where there's no room for a code on everything, evenly spaced targets
  get one and the D-pad does the last step.
- **Landing keeps your place,** as a text editor keeps the column moving between lines.
- **Letting go cancels,** codes ruled out by a press fade, and they're drawn as small button
  pictures.

**The right trigger: what can be done**

Mostly each screen's own, but a shape is forming:

- **A first button picks a group, a second picks within it,** as LT's do: the editor's table
  (A arithmetic, B branch), the memory viewer's settings (a setting, then its value).
- **A yes/no setting flips at once, and the codes stay up while RT's held,** to flip it back
  or flip others without pulling RT again; **one with several values swaps in its values'
  codes,** the current one marked, with RT still held, and they stay up until RT's let go,
  to swap between. A setting's own button among its values, when it has no value of its
  own, goes on to the next, as X does for View. A second stage's codes show the
  moment it starts, not when the controller next reports.
- **The D-pad's Right as a first button is for commands rather than content.** Left was too,
  until it became logic and shifts on 2026-12-11. **Right is the run group, as play points
  right:** Right A runs, as A does everywhere; Right Down runs into the memory viewer; Right
  Up, with stepping, starts paused. Right Right, a direction twice, goes further than the
  screen, as Up Up and Down Down do: it opens the catalogue, and is never anything else.
  Right Right ran until the user gave it to the catalogue on 2026-12-11.

**The sticks and bumpers**

- **The right stick's up and down page.** Its left and right mean start and end: of the
  program in the editor, of the group and then the row in the memory viewer.
- **History back and forward:** the memory viewer's LB and RB. Not yet consistent: the user's
  scratch note asks for the editor's on the right stick's left and right, where the editor's
  start and end are, and the editor's LB is the wheel. To settle when the editor gets history.

**Charts of what each button does**

- **Each group of four is a diamond, as its buttons are,** the user's standard from
  2026-12-12: listed from up at the top to down at the bottom, Left not indented, Up and Down
  (Y and A) indented one step alike, Right two. Each label follows its own button. The digits
  chart and the word-typing chart; `digits_chart::indent` is the one place it's set.

## The memory viewer

Designed with the user on 2026-12-10 and 11, item by item, from their scratch line "Memory
viewer?". Bytes in memory, viewed and edited as directly as the assembly editor shows
instructions. Marked *(later)* where it waits for the first version.

**One scene, configured by whoever opens it,** full screen with no side panel, pushed over
what opened it and left with the system button:

- **A range,** or none for free roam; **a starting address,** always inside it; **an
  address space:** physical, or a program's page table, a custom table *(later)*, perhaps
  with the MMU level, where the learner writes one. Kitsune translates through a table with
  the `AT` instruction rather than switching to it. **Editing is off** unless the opener
  turns it on.
- **The editor opens it** on its program, through the program's own table: the code from
  `0x0000` read-only (the editor owns it, and each run copies it in afresh), the unmapped gap
  as "nothing here", and the memory from `0x8000` editable, the bounds taken from `den`'s
  constants. On the RT table's Right group (Right A runs; Right Down runs
  and then shows memory; Right Up, with stepping, starts paused), from a register in the
  result panel, opening at its value *(later)*, and from a paused program and back
  *(with stepping)*.
- **The Menu opens free roam,** physical and read-only. A memory map colours each region by
  kind: RAM, device, device whose reads have side effects, and nothing. Only RAM is read;
  device rows show in their colour, unread. *(Later:)* reading a device row when asked, with
  a hold, and telling safe registers from those with side effects, from the register
  explorer's descriptions.
- **Editing free roam** is a setting like the rest, armed by holding A for about a second
  past a warning that writing there can crash Kitsune; shown in red while armed, and off
  again on leaving the viewer.
- **An edit just writes memory.** A run clears the program's memory, then can wait before its
  first instruction, so its starting state can be seen and edited *(with stepping)*. Editing
  is hex entry in every view, to start.

**Settings along the top,** each a label and its value. Hold RT and each lights up with its
code: a yes/no setting flips at once, and the codes stay up while RT's held, so it can be
flipped back, or others flipped, without pulling RT again (the user's choice on 2026-12-11);
one with several values swaps in its values' codes, the current one marked, a second code
picks, and they stay up to pick again until RT's let go. View's are hex on A, Kit64 on B and
ASCII on Y, instructions on Up, and X, its own button, goes on to the next view, again and
again. Refresh is drawn last, on the right, keeping its button. Saved on the card *(later)*.

**The instructions view,** the user's idea on 2026-12-11: hex, a row of 4 in one group as a
number, so each row reads as a disassembly does, the word then its instruction: read, or
only recognized, dimmer, as `ldrh ...`, or a grey `.word` where it isn't an instruction on the
Pi. Choosing it sets the row, grouping and numbers; another
view, or changing any of those three, ends it and puts back what it replaced, apart from the
one being changed. The cursor's instruction beside the selected address, shown in the other
views, is left out, as every row has its own. In the space on the right, the cursor's word up
close, as the Assembly editor shows its selected row: its bits coloured by operand and each
operand's value, or grey bits under `.word` where the form isn't known. Both draw it with
`kernel/src/scene/word_view.rs`.

- **Bytes per row:** the powers of 2 that fit the width, and full width; 32 by default, the
  user's choice on 2026-12-11 after using it (8 at first). **Grouping:** a space every 1, 2, 4 or 8 bytes, or none; 4 by default. A
  grouping bigger than the row grows the row, and nothing springs back; a row smaller than
  the grouping is grouped at its own size meanwhile, shown as `groups 2 (4)`, and the
  chosen grouping comes back once the row's big enough (the user's choice on 2026-12-11).
  Full width rounds down to whole groups.
- **Groups as stored or as numbers:** little or big endian, display only, per group, greyed
  out with no grouping; column offsets reverse within a group to stay true. Typing into a
  group shown as a number writes that number.
- **Direction:** left to right or back, top to bottom or back. Offsets, labels and addresses
  follow address order; the cursor, paging and codes follow the screen.
- **How bytes show:** hex, binary, decimal, Kit64 or ASCII (below).
- **Refresh:** live, re-reading the screen every frame (the default), or once, on coming onto
  the screen, on opening, and after each step or run. X refreshes once; held, it's live while
  held.

**Addresses without repeating them:** the top row's address on a header line with `XX` for
the label digits (`ff8762XX`), offsets across the top, and rows labelled with only their low
digits, as few as count one screen of bytes, so at most one rollover per screen. Rows past a
rollover have their labels in a second colour, and the address after it shows at the bottom
in that colour. The selected byte's full address at the end of the offsets' line, to try.
Relative addresses are pinned for later.

**Kit64,** a working title to reconsider: one character per byte, 64 symbols for the low six
bits, `0`-`9`, `a`-`z`, `A`-`Z`, `@` (62, every bit but the last) and `!` (63, every bit: wow,
and Metal Gear Solid), in four softened colours for the top two, paired: white (`00`-`3f`)
and gold `#E6C466` (`40`-`7f`), blue `#6FA8DC` (`80`-`bf`) and purple `#B08CE0`
(`c0`-`ff`), so the top bit picks warm or cool and the next the base or its shade. 0-15 read
as one hex digit. `00` is a dim grey `0`, here and in hex, so the rest stands out.

**ASCII, drawn so every byte shows:** the low seven bits pick the character; the top half is
inverted, black on white. `00` is blank and `ff` a solid box; a space gets a faint mark.
Control characters are caret notation's character in a softened red (`#E5534B`), red
standing for the caret: 1 is `A`, a line feed `J`, ESC `[`, DEL `?`; `80` is an inverted
`@`. The font's `0` becomes a slashed zero, and `@` is thickened.

**Below the rows:** the instruction line, decoding the aligned word holding the cursor when it
matches a form the editor knows (empty otherwise, as zero is `udf`), with a faint outline on
its 4 bytes. *(Fast follow:)* the bytes at the cursor read as numbers, u8/i8 to u64/i64, as a
table with the types as headings, perhaps an overlay while a button is held.

**Changed bytes** since the last read, step or run get a thin underline in a colour no view
uses, the same in every view, joining along runs. The cursor is a coloured outline, never
inversion, which the ASCII view uses.

**Moving around:** the D-pad a byte at a time; the right stick pages up and down, and goes to
the group's start or end, then the row's; LT a row's code, then, still held, codes for the
bytes underneath it, pressed top to bottom, one button each for 8 or fewer, only evenly
spaced bytes where they're too narrow; a row code keeps the cursor's place in the row. LT's
Up Up, Down Down and Right Right as in the editor. "Follow" jumps to the address the
cursor's 8 bytes hold, or a branch's target, and LB and RB go back and forward. Marking
where registers point is pinned for later.

## Poking hardware live

- **A register explorer, always available,** and opened by levels on their own device. Pick a
  device and see its registers as rows: name, address and live value, each split into named
  bit fields coloured as in the assembly editor, so a register and an instruction look like
  the same kind of thing. Changing a field writes the hardware at once. **First built
  2026-12-13, inside hands-on levels only** (`registers::explorer`, drawn by
  `scene/explorer_view.rs`): each register's 32 bits as boxes in `word_view`'s colours, its
  fields numbered underneath, the cursor's field described below, and the D-pad or arrows
  moving a bit at a time, with A or Enter flipping one. A write-only register's bit is
  written alone, as setting a pin is. Still to come: being always available, from the menu,
  on real devices, and reading registers with side effects only when asked.
- **Register descriptions are data,** after Arm's CMSIS-SVD format, written by us from
  Broadcom's *BCM2711 ARM Peripherals* and `hardware-notes.md`, as there's no official SVD.
  In the `registers` crate since 2026-12-13: SVD's device, register and field, and its
  `dim`, a run of alike fields written once, as `FSEL40` to `FSEL49`; the GPIO's four that
  drive the LED, so far.
  Registers with side effects on reading or writing, such as the UART's data register or
  write-one-to-clear status bits, are marked and never refreshed by themselves.
- **Two kinds of register:** memory-mapped device registers, and each core's own system
  registers, by name, through `mrs` and `msr`. For example the PMU's cycle counter
  `PMCCNTR_EL0`, about 25 million a frame at 1.5 GHz, shown live with its rate beside the
  steady 54 MHz system counter `CNTPCT_EL0`. Reading either is one instruction. Each core has
  its own PMU, so a level core's stub publishes its counters for Kitsune to show.
- **Handing devices over:** Kitsune always keeps one complete control path, a way in and a
  way out, and every other device is fair game. In the baseline that's USB and the display,
  so the UART, Ethernet and GPIO can simply be taken; Kitsune stops writing to the UART
  while it's taken. With a network connection, the control path can be the control page
  instead, and then USB and the whole display can be handed over too. Every handover is a
  lease: Kitsune first checks the replacement path works, by asking for a key press on it,
  and takes the device back by itself after a timeout unless confirmed, like a monitor's
  "keep these settings?". Handing back resets the device and sets it up again.

## The control page, served by Kitsune

A near-term goal, from the user: with one network cable, a learner opens a browser on the
local network and has controls, while every other device on the Pi is free to take. Both
modes stay: the server on a PC, as in development, and Kitsune's own.

- **Ethernet first,** as a proof of concept. **Wi-Fi is required for the project to be
  done,** but comes later: an SDIO bus, Cypress's firmware uploaded to the chip, then WPA2.
- **TCP from [smoltcp](https://github.com/smoltcp-rs/smoltcp),** a `no_std` Rust TCP/IP stack,
  adopted rather than written, so the page comes soon; it brings its own ARP and DHCP. Our own
  TCP may come later, perhaps as levels on building TCP from scratch.
- **A small HTTP server** serving the page from the SD card, and **WebSockets** for live data.
- **The page is a control panel, not a mirror** of the screen, which the learner sees on the
  monitor: the Den program's output and logs, its controls (start, stop, give the monitor
  back to Kitsune), and input to send it. Showing the screen could come later, sending only
  what changed, as VNC does, from the damage the frame loop already records.

## Wi-Fi settings

The user's design, 2026-12-13, as the chip came to scan (`docs/hardware-notes.md`, "The Wi-Fi
chip"). Joining is set up on the Pi itself, with the controller, so no passphrase passes
through a file, a PC or a conversation.

- **Buried under the system button:** hold View, then LT, and A, Wi-Fi's code on the system
  menu's settings page, opens it, the user's choice. Not a scene on the Menu, as it's the
  system's, not a program's.
- **It scans at once and lists the networks found,** each picked by its code with LT held,
  as select mode's rows are.
- **The passphrase is typed on the wild menu alone,** the word editor's held-RB characters,
  with no dictionary: one two-button code after another until every character's in.
- **Capitals are a separate button,** toggling case for the characters that follow, as the
  wild menu has no uppercase.
- **The buttons, settled as a start:** the character chart stays on screen, nothing held,
  each two-button code typing its character; RB toggles capitals, as it changes a word's
  case in the word editor, and the chart shows uppercase while they're on; LB erases the last
  character; Menu joins, as it ends entry in the word editor. The passphrase shows as it's
  typed, as two presses a character make slips easy to miss; hiding it can come later.

- **Networks are remembered,** the user's choice: once a join works, the network's name and
  passphrase are saved in a file on the card, so a mistyped one never is. The passphrase is
  obfuscated, XOR with a fixed key and written as hex, the user's choice, only so it isn't
  read and remembered at a glance; it's no protection against anyone who wants it. Storing
  the key it derives instead, as `wpa_passphrase` does, would be, and can replace it later.
- **Joined at boot** since 2026-12-13: just after Ready, the chip starts, in steps the main
  loop takes (`kernel/src/wifi/starting.rs`), the longest about 90 ms, then the join's asked
  for, and seen through, about 3.7 s, while everything else carries on. The Wi-Fi screen still lists the saved network first,
  marked saved, so rejoining is one code if that fails.

**Built 2026-12-13** (`kernel/src/scene/wifi_settings.rs`, its logic in the `wifi` crate), with
what the design left open settled as it went:

- **The chip starts when the screen first opens,** about a second, then scans, about 3, and
  stays running, so a network joined stays joined after the screen's left. Nothing else runs
  while the chip's busy, so the screen says what it's doing first, and drops whatever was
  pressed meanwhile rather than doing it late. {X} scans again.
- **Only WPA2 networks are listed,** each name once, however many bands or access points
  it's on, and none of the hidden ones. 24 at most, the rows the screen has. The one joined is
  marked joined.
- **A tap of View while typing goes back to the list,** as it goes back to moving in the word
  editor; from the list it leaves. LB erases a code begun before a character. On a keyboard,
  the characters type as they are, F3 is capitals, Backspace erases, and Enter joins.
- **A wrong passphrase stays typed,** with the network's verdict under it, as one slip in it is
  likelier than all of it wrong. Nothing's saved until a join works.

## Parked: above assembly

Waiting for the assembly foundation, by the "assembly first" principle.

- **Nodes.** Tiny assembly functions as blocks, connected by inputs and outputs like
  Blender's geometry nodes, deliberately not like Scratch, to build a raw little operating
  system, on top of the editor's layer of relationships. Open: what a wire carries and what
  sets the order. Pure values (Blender), values plus execution wires (Unreal's Blueprints),
  or streams over time (Pure Data, Max/MSP, Node-RED). A value wire could be ARM's calling
  convention, inputs in `x0` to `x7` and the result in `x0`, with the graph generating the
  calls between nodes as real instructions to open in the assembly editor, which teaches
  calling conventions. Claude's hunch: values plus execution order first, as an OS is mostly
  doing things in order, and streams later for devices.
- **Messages and tricks.** A message composer: each kind of message (a USB setup packet, a
  mailbox request, a UART byte, an Ethernet frame) described as data, its fields filled in
  and its reply split into fields, after Wireshark's dissectors. Scripts as recordings, not
  text: what's done by hand in the explorer or composer recorded as steps, replayed and
  edited as data, with steps like "wait until this bit is set" or "repeat 10 times". "Show
  me this as code" turns a recording into assembly to open in the editor, a bridge from
  playing to programming, and later to nodes. A name for recordings: **tricks**, as kitsune
  are tricksters; you teach the fox a trick by doing it once.

## Parked: a game that teaches trigger mode

The user's idea, 2026-12-09, for later: a game made for Kitsune OS that teaches going to
things by their codes (see "Trigger mode"), with "Trigger" in its title and its art inspired
by Aki.

- An adventure, not only a shooter: puzzles, exploring, items, keys and doors, characters to
  talk to, and shops.
- The character has a gun, for switches and targets out of reach. Holding the trigger button
  shows a code on each, and the puzzle is picking the right one.
- **An enemy's code is as long as its health,** a button for each point: a bat has 1 and is
  popped out of the air, and a tough enemy 5 or more.
- Open: with 8 buttons, a ninth bat can't have a one-button code of its own. The user's
  suggestion: only the 8 closest can be targeted.
