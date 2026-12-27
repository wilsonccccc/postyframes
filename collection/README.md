# Shared collection

Scenes and movements to put into your own film, each with its maker, source and licence. Whole films stand in [templates](../templates).

| Entry | Kind | What it is | By | Licence |
|---|---|---|---|---|
| [Deal the cards](deal-the-cards) | movement | Cards fly in from the sides one after another and stay a little crooked. For three offers, reasons or dates. | [xhusnain](https://github.com/xhusnain) | Apache-2.0 |
| [Hang and settle](hang-and-settle) | movement | Something drops onto a hook, swings, and comes to rest. For a sign, a tag, a medal or a lamp. | [xhusnain](https://github.com/xhusnain) | Apache-2.0 |
| [Postcard](postcard) | scene | A postcard comes in, a boat crosses its picture, the stamp lands. For a greeting, a thank you or news from a place. Best in a tall film. | [xhusnain](https://github.com/xhusnain) | Apache-2.0 |

## Use one

- **A scene:** copy its folder beside your film and write `<scene src="postcard/scene.html"/>`. Change the words in `scene.html`.
- **A movement:** copy the `<style id="take">` block of its `film.html` into your film, and give your element the class.
- `film.html` in each folder shows the entry alone: `postyframes render film.html -o film.mp4`. What can be changed stands in `entry.json`.

## Add one

One folder, one pull request:

- `film.html` shows it alone, 3 to 8 seconds. `check` gives no error.
- A scene also has `scene.html`, which `film.html` loads. A movement has one `<style id="take">` in `film.html`.
- `entry.json` has `name`, `kind` (`scene` or `movement`), `for` (one or two sentences), `by` (you, with a link), `source`, `licence`, `engine` (the version you used) and `change` (what others may change).
- `source` says where it comes from: "made for this collection", or the address of the original. `licence` is one of `Apache-2.0`, `MIT`, `CC0-1.0` or `CC-BY-4.0`, and it must be true: only add what you may give away, also for commercial use.
- A picture, a sound, a font, a clip or a `.json` animation needs `name.licence.txt` beside it, like `song.mp3` and `song.licence.txt`. That file says who made it and where it comes from, and has one line `Licence: ` with one of the four above, like `Licence: CC0-1.0`.
- The files themselves stand in the folder: no links, no hidden files, no folders inside. It stays under 3 MB.
- No `<script>` and no `js=`, no web address, no path out of the folder (`../`, `/…`), no `data:` and no `&#…;`. The test looks for these in the text of your films, also in comments.
- Add the row to the table above, in the order of the alphabet. Names and companies are invented.

The test `every_entry_of_the_collection_has_a_source_and_a_licence` checks these rules.
