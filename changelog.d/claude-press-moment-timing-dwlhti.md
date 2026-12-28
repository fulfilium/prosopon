# Changelog

- Breaking: a press with `When::Release` tells the instant of its click, when it acts, in place of the instant the finger or the key went down. So it is later by as long as the finger or Space was held; by Enter, a named shortcut and a screen reader it is as before. `When::Down` is as before. To upgrade, ONE way: move your Prosopon `rev`; where a program needs the instant the finger went down, give that press `When::Down`, which also acts then.
