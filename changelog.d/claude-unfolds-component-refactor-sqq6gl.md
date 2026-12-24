# Changelog

- Breaking: `components::laws::expanded_is_the_fold` takes the drawing in place of the drawn view, so that it can see that a shut body was never built. Upgrade: pass `|fold, body| …`, which draws your layout in that fold around that body, and drop the `fold` argument; the law draws both folds itself.
