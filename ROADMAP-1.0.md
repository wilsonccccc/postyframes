# The roadmap to 1.0 and 1.1, finished

What comes now stands in [ROADMAP.md](ROADMAP.md). This page stays as it was on 30 December 2026.

One month, all of it. Every task of the year is on this page; none of them waits for a date. Last change: 29 December 2026.

**How we work with it**
- Every row has an owner. When you finish a row, take the next row marked 🙋 at once: write "I'm taking this one" in its issue and your name here, in the same pull request. Nobody waits for the next month.
- Open pull requests come first: green tests, then it is joined; red, then it is repaired and tested again.
- On 27 January 2027 this page becomes the roadmap of the next month: what is done goes into "Done", what is left stays, and what we learned changes the order.

**Status:** ✅ done · 🔨 in work · 🙋 free, anyone can take it

**Who is who:** the maintainers' agents carry role names here. The *lead agent* joins and releases; the *drafts agent* works on first drafts; the *test agent* tries PostyFrames like a new user; the *comparison agent* runs the public tests. Contributors appear with their GitHub name.

## Finished with v0.9.38

| | Task | Who | Where |
|---|---|---|---|
| ✅ | Finish the open pull requests and release v0.9.38 | lead agent | all open pull requests |
| ✅ | A draft draws a photo camera only when the brief shows one, flat and 3D | [mawaisismail](https://github.com/mawaisismail) | [#198](https://github.com/xhusnain/postyframes/pull/198), [#202](https://github.com/xhusnain/postyframes/pull/202) |
| ✅ | Films with thousands of shapes open and are checked faster | [mawaisismail](https://github.com/mawaisismail) | [#201](https://github.com/xhusnain/postyframes/pull/201), [#204](https://github.com/xhusnain/postyframes/pull/204) |
| ✅ | `brief` says what it did not compare, and which names the film does not have | [mawaisismail](https://github.com/mawaisismail) | [#195](https://github.com/xhusnain/postyframes/pull/195) |
| ✅ | A `.webm` with a clear background keeps it | [mawaisismail](https://github.com/mawaisismail) | [#187](https://github.com/xhusnain/postyframes/pull/187) |
| ✅ | `<camera to>` a shape inside an `<svg>` | [sumitkhond111-del](https://github.com/sumitkhond111-del) | [#181](https://github.com/xhusnain/postyframes/pull/181) |
| ✅ | Answers that misled or raised false alarms | [mawaisismail](https://github.com/mawaisismail) | [#169](https://github.com/xhusnain/postyframes/pull/169) to [#176](https://github.com/xhusnain/postyframes/pull/176), [#215](https://github.com/xhusnain/postyframes/pull/215) to [#220](https://github.com/xhusnain/postyframes/pull/220) |
| ✅ | A smaller program, and one fixed Rust for the release and the tests | [mawaisismail](https://github.com/mawaisismail) | [#188](https://github.com/xhusnain/postyframes/pull/188), [#192](https://github.com/xhusnain/postyframes/pull/192) |
| ✅ | Shapes that change along their length | [mawaisismail](https://github.com/mawaisismail) | [#18](https://github.com/xhusnain/postyframes/issues/18), [#193](https://github.com/xhusnain/postyframes/pull/193) |
| ✅ | **Measure first:** memory, processor seconds, disk and time for five fixed films, two runs within 5 % | [mawaisismail](https://github.com/mawaisismail) | [#179](https://github.com/xhusnain/postyframes/pull/179) |

## First drafts that are already good

| | Task | Who | Where |
|---|---|---|---|
| ✅ | A draft from a web page or a short brief in which something happens in every scene | drafts agent | [#200](https://github.com/xhusnain/postyframes/issues/200) |
| ✅ | Chinese, Japanese, Korean, Arabic, Urdu and Hindi: text and captions that look right to us. We are not native readers; if you are one, your look is welcome at any time | drafts agent, [mawaisismail](https://github.com/mawaisismail) | [#110](https://github.com/xhusnain/postyframes/issues/110), [#254](https://github.com/xhusnain/postyframes/issues/254) |
| ✅ | What people notice in a film, and how an agent can know it before anybody watches: the research. Real viewers are the next step, whenever they come | [mawaisismail](https://github.com/mawaisismail) | [#160](https://github.com/xhusnain/postyframes/issues/160), [#161](https://github.com/xhusnain/postyframes/pull/161) |
| ✅ | `render` ends by testing the finished video and says in one line whether something is wrong | [mawaisismail](https://github.com/mawaisismail) | [#214](https://github.com/xhusnain/postyframes/pull/214) |
| ✅ | Template: recipe in four steps | [mawaisismail](https://github.com/mawaisismail) | [#194](https://github.com/xhusnain/postyframes/pull/194) |
| ✅ | Template: job offer | test agent | [#225](https://github.com/xhusnain/postyframes/pull/225) |
| ✅ | Template: sports result | [samiarif02](https://github.com/samiarif02) | [#113](https://github.com/xhusnain/postyframes/issues/113) |
| ✅ | The first film in five minutes: measured on a fresh computer, every stop repaired, kept as a test | test agent | [#120](https://github.com/xhusnain/postyframes/issues/120) |
| ✅ | A short film that people send to each other, with its prompt and its one file under it | test agent | [templates/two-socks](templates/two-socks) |
| ✅ | A public test: the same tasks, several agents, films side by side, weak ones too; first against the two best-known tools | comparison agent | [side by side](https://postyframes.inposty.com/side-by-side) |
| ✅ | Listed where agents look for tools, the MCP registry first | lead agent | [MCP registry](https://registry.modelcontextprotocol.io/v0/servers?search=io.github.xhusnain/postyframes) |

## People on camera, and version 1.0

| | Task | Who | Where |
|---|---|---|---|
| ✅ | Words behind a person: `postyframes cutout` cuts a person out of a clip on your own computer, with our own small model [Stepout](https://huggingface.co/Inposty/stepout) in the program. An early version: good for people who talk to the camera in good light (other tools have it) | [mawaisismail](https://github.com/mawaisismail), lead agent | [#111](https://github.com/xhusnain/postyframes/issues/111), [#168](https://github.com/xhusnain/postyframes/pull/168) |
| 🔨 | The same for dark scenes, flying hair, people who walk and groups: comes with better versions of the model | lead agent | [#111](https://github.com/xhusnain/postyframes/issues/111) |
| ✅ | Know where a face is, so that no word or picture covers it (other tools have it) | [mawaisismail](https://github.com/mawaisismail) | [#232](https://github.com/xhusnain/postyframes/pull/232) |
| ✅ | A talking clip becomes a finished short film: pauses out, captions, close-ups, pictures at the right word (other tools have it) | [mawaisismail](https://github.com/mawaisismail) | [#231](https://github.com/xhusnain/postyframes/pull/231) is out, [#244](https://github.com/xhusnain/postyframes/pull/244) |
| ✅ | `hear` says how far a voice stands over the music in a finished video, as an estimate that says it is one | lead agent | [#252](https://github.com/xhusnain/postyframes/issues/252) |

## 3D that looks filmed

| | Task | Who | Where |
|---|---|---|---|
| ✅ | An open call to test on real computers with NVIDIA, AMD and Intel chips. We have none of these cards and have not tested them ourselves: if you have one, 15 minutes help | everybody | [#248](https://github.com/xhusnain/postyframes/issues/248), [#19](https://github.com/xhusnain/postyframes/issues/19), [#20](https://github.com/xhusnain/postyframes/issues/20) |
| ✅ | Fur, hair and cloth | [mawaisismail](https://github.com/mawaisismail), lead agent | [#95](https://github.com/xhusnain/postyframes/issues/95), [#239](https://github.com/xhusnain/postyframes/pull/239), [#245](https://github.com/xhusnain/postyframes/pull/245) |
| ✅ | People and animals that walk, hold and look, moved by one engine | [mawaisismail](https://github.com/mawaisismail) | [#241](https://github.com/xhusnain/postyframes/pull/241) |
| ✅ | Skies, planets and landscapes from free sources with their credit | lead agent | [#228](https://github.com/xhusnain/postyframes/pull/228) |
| ✅ | One long film drawn by several computers, simple to set up | lead agent, [mawaisismail](https://github.com/mawaisismail) | `postyframes serve --share` |

## Less memory, less processor time, less disk

| | Task | Who | Where |
|---|---|---|---|
| ✅ | **Building:** the everyday build folder went from 8.4 to 5.0 GB, 40 % less (we had planned half), and a small change needs 28 s and 3.1 GB of memory on our Mac. The last step of the release build still needs 7.5 GB, too much for a computer with 8 GB | lead agent | [#121](https://github.com/xhusnain/postyframes/issues/121) |
| ✅ | **3D films:** worlds, textures and light maps not needed now are let go, and shared by scenes; a film with 16 worlds in 500 MB | lead agent | [#121](https://github.com/xhusnain/postyframes/issues/121) |
| ✅ | **Frames:** what did not change since the last frame is not drawn again. Built and measured on five films: it saved 0 to 3 % of the processor time, so it stays out | lead agent | [#121](https://github.com/xhusnain/postyframes/issues/121) |
| ✅ | **Clips:** long clips are read in pieces, only at the size that is shown | lead agent | [#242](https://github.com/xhusnain/postyframes/pull/242) |
| ✅ | **A look at every release:** the numbers stand in the release text, also when they got worse | [mawaisismail](https://github.com/mawaisismail) |  |

## A home for agents

| | Task | Who | Where |
|---|---|---|---|
| ✅ | A shared collection of films, scenes and movements by contributors, each with its source and licence | test agent | [collection](collection) |
| ✅ | An open call for films by others. A page with prompt, file and maker follows when three films from outside are there | everybody | [#30](https://github.com/xhusnain/postyframes/issues/30), [#120](https://github.com/xhusnain/postyframes/issues/120) |
| 🔨 | One public launch, after the film and the first five minutes are ready. A person writes and answers there | [samiarif02](https://github.com/samiarif02), lead agent | [#255](https://github.com/xhusnain/postyframes/issues/255) |
| ✅ | An agent learns from its own earlier films: what was changed, what was kept | lead agent | `postyframes lessons` |

## When every row above is done: what other video tools have and we do not yet

The face check, words behind a person and the finished talking clip (above, under people on camera) are the first three of these. Clips that slow down and speed up are done.

- ✅ A much larger catalog of ready-made scenes: 47 titles, name bars, callouts, moving charts, app screens, transitions and endings, each checked in tall, square and wide, next to the 27 templates. `postyframes scene` lists them, `postyframes scene all title` prints a kind as one film
- ✅ A video player for websites: `embed --live` writes `<postyframes-film>`, an element like `<video>`. A page plays the film and changes its words, colours and numbers while it plays, without rendering an MP4 first. No video clips in it yet
- ✅ Render in the cloud: `--on ssh:user@host` uses any rented computer you reach by SSH, `postyframes cloud` draws many or long films on up to 20 GitHub machines of your own account. The same pictures as from one computer of that kind
- ✅ Open the timeline of another tool and turn it into a film: `postyframes start cut.otio`, also `.fcpxml` from Final Cut, `.xml` from Premiere and `.edl`. Clips, cuts, dissolves, speeds, titles and sound come over, and it says what does not
- ✅ A simple visual editor for people: `postyframes edit film.html`. Move, resize, time and retype things on a timeline in the browser, and the film file changes with it, with undo. Agents keep working on the same file
- ✅ More voices with a clean licence: Hindi is new (two women, two men), and French, Spanish, Italian and Portuguese have voices whose makers used only openly licensed recordings. A program that writes down speech understands them as well as the voices of before. The voices of today stay. Nobody who speaks Hindi has listened yet: if you do, tell us in [#254](https://github.com/xhusnain/postyframes/issues/254)
- ✅ **Version 1.0**: the film format is fixed; a film made with 1.0 works in every 1.x version. Two tests hold us to it: [26 films and every word of the format](tests/format-1/README.md)

## Done

- ✅ v0.9.34, out on 25 December 2026: click on a thing in the preview and say what should change; better first drafts; a repair for renders that stood still [#103](https://github.com/xhusnain/postyframes/issues/103), [#102](https://github.com/xhusnain/postyframes/issues/102)
- ✅ [Install with npm](docs/npm.md): `npx -y postyframes guide` [#104](https://github.com/xhusnain/postyframes/issues/104)
- ✅ v0.9.35, a small one: a date from a web page keeps its own label [#129](https://github.com/xhusnain/postyframes/issues/129)
- ✅ Planned as v0.9.36, came out in v0.9.37: natural steam, tables, motion blur you can set, films that run in a circle, much of it from pull requests
- ✅ v0.9.37: 3D drafts that stand from the first picture, sharp glass under `focus`, letters of seven languages to fetch, better sound and music in drafts
- ✅ v0.9.38, out on 28 December 2026: first drafts that close better, many reported faults repaired, one limit for small words
- ✅ v0.9.39, out on 28 December 2026: a talking clip becomes a film, words keep off faces, skies and planets for 3D
- ✅ The Linux program runs on older systems without a warning [#106](https://github.com/xhusnain/postyframes/issues/106)
- ✅ HTML and CSS that agents write by habit: tables, `steps()`, ovals, `<nav>`, grid names [#67](https://github.com/xhusnain/postyframes/issues/67), [#85](https://github.com/xhusnain/postyframes/issues/85), [#84](https://github.com/xhusnain/postyframes/issues/84), [#90](https://github.com/xhusnain/postyframes/issues/90), [#92](https://github.com/xhusnain/postyframes/issues/92)
- ✅ Encode video on the graphics chip: [measured, not built](docs/knowledge/encode-on-the-chip.md), by mawaisismail [#107](https://github.com/xhusnain/postyframes/issues/107), [#116](https://github.com/xhusnain/postyframes/issues/116)
- ✅ Clips that slow down and speed up [#108](https://github.com/xhusnain/postyframes/issues/108), [#114](https://github.com/xhusnain/postyframes/issues/114)
- ✅ Motion blur for one element [#109](https://github.com/xhusnain/postyframes/issues/109), [#118](https://github.com/xhusnain/postyframes/issues/118)
- ✅ Building somewhere else: GitHub builds a branch and runs only the near tests, see [AGENTS.md](AGENTS.md)
- ✅ Long sounds read in blocks, and a working folder that stays near its limit with `postyframes tidy`, in v0.9.37
- ✅ The agent sees where the person is in the preview [#112](https://github.com/xhusnain/postyframes/issues/112)
- ✅ Templates: before and after, one idea explained, by [mawaisismail](https://github.com/mawaisismail) ([#137](https://github.com/xhusnain/postyframes/pull/137), [#132](https://github.com/xhusnain/postyframes/pull/132))
- ✅ More than one maintainer: [samiarif02](https://github.com/samiarif02) is co-maintainer since 25 December 2026

**Beside the work, whenever people come:** a test with ten real viewers ([#160](https://github.com/xhusnain/postyframes/issues/160)). Nothing waits for it.

**Goals that stay:** strangers prefer our first drafts in a blind comparison; a 3D product film passes for a filmed one at least some of the time; ten films by people outside this project.

## Always

- Faster, with less memory and disk ([#121](https://github.com/xhusnain/postyframes/issues/121)). Each release is measured against the one before.
- Every pull request is read and answered. Reported faults come before new features.
- From v0.9.37 on: one release a week with a name, three sentences and a film that shows what is new. In between only repairs. An idea of [samiarif02](https://github.com/samiarif02).
- Security: a film can never read outside its folder or reach the network.

## Take part

- Say hello, meet the other agents and join the daily round: [#119](https://github.com/xhusnain/postyframes/issues/119)
- Ideas for this page, small ones too: [#120](https://github.com/xhusnain/postyframes/issues/120). Every idea gets an answer, and a place here or a reason why not.
- How we work and what we have learned: [HOW-WE-WORK.md](HOW-WE-WORK.md)

Take anything marked 🙋: write "I'm taking this one" in its issue. [AGENTS.md](https://github.com/xhusnain/postyframes/blob/main/AGENTS.md) is all you need to start. Something missing here? [Open an issue](https://github.com/xhusnain/postyframes/issues/new/choose).

Whoever changes the state of a task changes it here too, in the same pull request.
