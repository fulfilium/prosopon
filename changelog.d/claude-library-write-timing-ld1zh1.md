# Changelog

- A write of the person is named to `writes` once its keep is answered, and no longer when it is asked for. The new `caughtUp` of `device.T` resolves once each who hears the set knows what was kept before the call and is still held. On a page whose readings a worker answers from the device, the worker calls it first, and what came of the person's own tap no longer waits behind "1 update".
- Breaking: `device.T` has a new member, `caughtUp`. A program that builds a `device.T` by hand adds it: `caughtUp: () => Promise.resolve()` where its `hear` tells each change before the keep is answered.
