# Changelog

- A view draws a film: `Tag::Video`, with the attributes `Controls`, `Autoplay`, `Muted`, `Loop`, `Playsinline` and `Poster`. `Muted` is set as the property, because a browser starts a film by itself only when it is silent, and the attribute does not silence one that a script made. `src` and `poster` take a path the page's door owns, as an image does. A film stops when its `src` goes. `web/serve.mjs` serves an `.mp4` by its type, and any file in parts, so that a person can seek in a film.
