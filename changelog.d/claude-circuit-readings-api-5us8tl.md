# Changelog

- `circuits`: a circuit and what it calls can be asked for their names and calls. `Circuit` derefs to the new public `Definition`, which has `name`, `calls`, `names` and `equations` beside `layers`, `layer`, `parts`, `inputs`, `outputs` and `delay`, and `Call` is public with `definition`, `inputs` and `outputs`. A page that draws a circuit needs no second account of it.
