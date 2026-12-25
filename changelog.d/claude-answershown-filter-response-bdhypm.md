# Changelog

- The answer to what a person asked for is on the page once it is heard, also when something new was waiting. When the ask was made from a reading that the page's older model lacks, that model cannot take the answer, so the page shows the model now, with all that waited. An answer that the older model can take still lets in nothing else.
- Breaking: `Program::Effect` must be `Clone + PartialEq`, `Frame::effects` and `Stepped::effects` hold `Aged<Effect>`, and `Hearing::Asked` carries the age of the ask. To upgrade, derive `Clone` and `PartialEq` on an effect type of your own. A host of your own reads `.effect` of each, keeps `.after` with an ask of the person's, and hears its answer as `Hearing::Asked(after)`; `Host` does this for you.
