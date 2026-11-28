import Buffer from 'bare-buffer'
import Bundle from 'bare-bundle'

type ObfuscateLevel = 'low' | 'medium' | 'high'

interface ObfuscateOptions {
  /**
   * A preset that sets the defaults for the individual passes below (default `'medium'`). `'low'`
   * renames only, `'medium'` adds the string array and property rewriting, and `'high'` adds control
   * flow flattening and dead code. Any pass set explicitly overrides the preset.
   */
  level?: ObfuscateLevel
  /**
   * Move string literals into a per-module array and replace each with a lookup, so the strings no
   * longer appear verbatim in the source (default set by `level`).
   */
  strings?: boolean
  /**
   * Rewrite static property access such as `obj.foo` into computed access `obj['foo']` (default set
   * by `level`). Most useful together with `strings`, which then hides the property name.
   */
  properties?: boolean
  /**
   * Rename local bindings, including the top-level bindings of CommonJS modules, to short opaque
   * names (default set by `level`).
   */
  rename?: boolean
  /**
   * Flatten the control flow of functions into a dispatcher driven by a state variable, so the order
   * of a function's top-level statements is no longer visible in the source (default set by `level`).
   * Nested statements are left as they are. Adds runtime overhead, so it is off except at the
   * `'high'` level.
   */
  controlFlow?: boolean
  /**
   * Insert dead branches guarded by comparisons that are always false, so real code is mixed with
   * code that never runs (default set by `level`). Adds size, so it is off except at the `'high'`
   * level.
   */
  deadCode?: boolean
  /**
   * Remove insignificant whitespace from modules and JSON files (default `true`).
   */
  whitespace?: boolean
  /**
   * Remove comments from modules (default `true`).
   */
  comments?: boolean
  /**
   * Seed for the randomness that drives name and layout choices (default `0`). The same seed and
   * input always produce the same output; change it to vary the result.
   */
  seed?: number
}

interface ObfuscateDiagnostic {
  url: string
  start: number
  end: number
  message: string
}

/**
 * Obfuscate the modules of `bundle` and return a new bundle. Each file is handled according to the
 * `type` recorded for it in the bundle header, or its extension if none is recorded: `script` and
 * `module` files are obfuscated, `json` files have their whitespace removed, and other files are
 * left untouched. Files listed as assets are always left untouched.
 *
 * Obfuscation raises the cost of reading the code; it does not make the code secret. The strings and
 * logic are still present and recoverable with effort.
 * @throws {SyntaxError} a module cannot be parsed. The error has a `diagnostics` property listing
 * every problem found.
 */
declare function obfuscate(bundle: Bundle | Buffer, opts?: ObfuscateOptions): Bundle

declare namespace obfuscate {
  export { type ObfuscateLevel, type ObfuscateOptions, type ObfuscateDiagnostic }
}

export = obfuscate
