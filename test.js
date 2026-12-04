const test = require('brittle')
const Bundle = require('bare-bundle')
const compile = require('bare-bundle-compile')
const obfuscate = require('.')
const obfuscateModule = require('./module')

function run(bundle) {
  return eval(compile(bundle)).exports
}

function sources(bundle) {
  const out = {}
  for (const [url] of bundle) out[url] = bundle.read(url).toString()
  return out
}

test('default obfuscation preserves exports', (t) => {
  const bundle = new Bundle()
    .write(
      '/main.js',
      `
      const dependency = require('./values')
      let total = 0
      for (const value of dependency.values) total += value
      module.exports = { total, greeting: dependency.greet('bare') }
      `,
      { main: true, imports: { './values': '/values.js' } }
    )
    .write(
      '/values.js',
      `
      function greet(name) {
        return 'hello ' + name
      }
      exports.values = [1, 2, 3]
      exports.greet = greet
      `
    )

  t.alike(run(obfuscate(bundle)), { total: 6, greeting: 'hello bare' })
})

test('every level preserves exports', (t) => {
  const bundle = new Bundle().write(
    '/main.js',
    `
    function fib(n) {
      if (n < 2) return n
      let a = 0
      let b = 1
      for (let i = 2; i <= n; i++) {
        const next = a + b
        a = b
        b = next
      }
      return b
    }
    const labels = { tenth: 'fib(10)' }
    module.exports = { value: fib(10), label: labels.tenth }
    `,
    { main: true }
  )

  for (const level of ['low', 'medium', 'high']) {
    t.alike(run(obfuscate(bundle, { level })), { value: 55, label: 'fib(10)' }, `level ${level}`)
  }
})

test('string literals are moved out of the source', (t) => {
  const bundle = new Bundle().write('/main.js', `module.exports = 'a-very-distinctive-marker'`, {
    main: true
  })

  const obfuscated = obfuscate(bundle, { strings: true, rename: false })

  t.is(run(obfuscated), 'a-very-distinctive-marker')
  t.absent(
    sources(obfuscated)['/main.js'].includes('a-very-distinctive-marker'),
    'the literal no longer appears verbatim'
  )
})

test('string literals in property-key position are left intact', (t) => {
  const bundle = new Bundle().write(
    '/main.js',
    `
    const obj = { 'a-b': 1, 'c-d': 2 }
    class C { 'e-f'() { return 'g-h' } }
    const { 'a-b': x } = obj
    module.exports = { x, sum: obj['a-b'] + obj['c-d'], m: new C()['e-f']() }
    `,
    { main: true }
  )

  t.alike(run(obfuscate(bundle, { level: 'medium' })), { x: 1, sum: 3, m: 'g-h' })
})

test('control flow flattening preserves branching behavior', (t) => {
  const bundle = new Bundle().write(
    '/main.js',
    `
    function classify(n) {
      if (n < 0) return 'negative'
      if (n === 0) return 'zero'
      let sum = 0
      for (let i = 1; i <= n; i++) {
        if (i % 2 === 0) continue
        sum += i
      }
      return 'positive:' + sum
    }
    module.exports = [classify(-1), classify(0), classify(5)]
    `,
    { main: true }
  )

  t.alike(run(obfuscate(bundle, { level: 'high' })), ['negative', 'zero', 'positive:9'])
})

test('seed changes the output but not the behavior', (t) => {
  const bundle = new Bundle()
    .write('/main.js', `module.exports = require('./dep').tag`, {
      main: true,
      imports: { './dep': '/dep.js' }
    })
    .write('/dep.js', `exports.tag = 'tagged'`)

  for (const level of ['medium', 'high']) {
    const a = obfuscate(bundle, { level, seed: 1 })
    const b = obfuscate(bundle, { level, seed: 2 })

    t.is(run(a), 'tagged', `level ${level} seed 1 runs`)
    t.is(run(b), 'tagged', `level ${level} seed 2 runs`)
    t.unlike(sources(a)['/main.js'], sources(b)['/main.js'], `level ${level} varies with the seed`)
  }
})

test('a syntax error is reported with a location', (t) => {
  const bundle = new Bundle().write('/main.js', `const = `, { main: true })

  t.exception.all(() => obfuscate(bundle), /main\.js:\d+:\d+/)
})

test('assets are left untouched', (t) => {
  const bundle = new Bundle().write('/data.bin', 'const notcode =', {
    asset: true
  })

  t.is(sources(obfuscate(bundle))['/data.bin'], 'const notcode =')
})

test('a module is obfuscated the same way for the same seed and URL', (t) => {
  const source = [
    'function greet(name, loud) {',
    "  if (loud) return 'HELLO ' + name.toUpperCase()",
    "  return 'hello ' + name",
    '}',
    'module.exports = greet'
  ].join('\n')

  const obfuscated = (seed) =>
    obfuscateModule('file:///app/greet.js', source, { level: 'high', seed }).source.toString()

  t.is(obfuscated(1), obfuscated(1))
  t.not(obfuscated(1), obfuscated(2))

  const module = { exports: {} }

  new Function('module', obfuscated(1))(module)

  t.is(module.exports('bare', true), 'HELLO BARE')
  t.is(module.exports('bare', false), 'hello bare')
})

test('a JSON module loses its whitespace, and other files are returned as they are', (t) => {
  t.is(obfuscateModule('file:///app/data.json', '{ "a": 1 }').source.toString(), '{"a":1}')
  t.is(obfuscateModule('file:///app/notes.md', '#  Notes ').source.toString(), '#  Notes ')
})

test('a module that cannot be obfuscated is reported where the problem is', (t) => {
  try {
    obfuscateModule('file:///app/broken.js', 'const a = 1\nlet = ;')
    t.fail('should throw')
  } catch (err) {
    t.ok(err instanceof SyntaxError)
    t.is(err.message, 'Unexpected token at file:///app/broken.js:2:7')
  }
})
