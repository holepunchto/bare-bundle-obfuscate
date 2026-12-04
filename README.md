# bare-bundle-obfuscate

Obfuscate the modules of a Bare bundle. The obfuscator takes a bundle and returns a new bundle, so it fits between bundling and either writing a `.bundle` file or compiling the bundle with `bare-bundle-compile`. It is meant to run at build time.

```
npm i bare-bundle-obfuscate
```

## Usage

```js
const Bundle = require('bare-bundle')
const obfuscate = require('bare-bundle-obfuscate')

const bundle = new Bundle().write('/main.js', "module.exports = 'hello ' + 'world'", {
  main: true
})

obfuscate(bundle).read('/main.js').toString()
```

## What it does, and does not, protect

Obfuscation raises the cost of reading the code. It does not make the code secret. Every string and every branch is still present in the bundle and still runs, so a determined reader, with the right tooling or a capable model, can recover what the code does. Treat this as a deterrent against casual inspection and automated scraping, not as a way to keep a secret. Anything that must stay secret, such as a key, does not belong in code you ship, obfuscated or not.

What it is good for is raising the cost of reading code far enough that waiting for a later release, or asking, is the easier path. It is a poor fit for anything stronger.

## Passes

Each pass can be turned on or off on its own. The `level` preset sets the defaults, and any pass set explicitly overrides it.

| Pass          | `low` | `medium` | `high` | What it does                                                              |
| ------------- | :---: | :------: | :----: | ------------------------------------------------------------------------- |
| `rename`      |  on   |    on    |   on   | Rename local bindings to short opaque names.                              |
| `strings`     |  off  |    on    |   on   | Move string literals into a per-module array and look them up by index.   |
| `properties`  |  off  |    on    |   on   | Rewrite `obj.foo` into computed access `obj['foo']`.                      |
| `controlFlow` |  off  |   off    |   on   | Flatten a function's top-level statements into a state-driven dispatcher. |
| `deadCode`    |  off  |   off    |   on   | Insert dead branches guarded by comparisons that are always false.        |

`rename`, `strings` and `properties` are cheap and preserve runtime behavior at close to no cost. `controlFlow` and `deadCode` add runtime overhead and size, which is why they are off below the `high` level. `controlFlow` only reorders the top-level statements of a function behind the dispatcher; nested branches are left as they are. When the obfuscator cannot flatten a function safely, it leaves that function as it is rather than risk changing its behavior.

The `whitespace` and `comments` options strip insignificant whitespace and comments and are on by default at every level.

## Determinism

The same seed and input always produce the same output, so builds are reproducible. Pass a different `seed` to vary the result.

```js
obfuscate(bundle, { level: 'high', seed: 42 })
```

### Single modules

`bare-bundle-obfuscate/module` obfuscates one module at a time, before there is a bundle. It takes the URL and source of the module and the same options, and `type` in place of the type a bundle header records:

```js
const obfuscateModule = require('bare-bundle-obfuscate/module')

const { source } = obfuscateModule('file:///app/main.js', "module.exports = 'hello'", { seed: 42 })
```

The URL seeds the module as its key would in a bundle, so the same seed, URL and source always give the same output. Obfuscating keeps the extension of a module, so `extension` is that of the URL. A file that a bundle would leave untouched is returned as it is.

## License

Apache-2.0
