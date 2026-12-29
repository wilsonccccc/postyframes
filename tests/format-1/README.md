# What a film made with 1.0 relies on

`films/` are films as they were when the format was fixed, `pictures.txt` is how they looked (each picture in 100 fields, their mean colours, drawn by v0.9.41 on a Mac), `words.txt` lists every tag, attribute, CSS property, movement, part, set and thing of the format.

Two tests hold every 1.x to them: `films_made_with_1_0_look_the_same` and `every_word_of_the_format_of_1_0_is_still_known`. If one of them fails, change the program and not these files. Never edit a frozen film. After a release with new words, words can be added: `PF_FREEZE=1 cargo test every_word_of_the_format`, and look at the diff: lines may only grow.
