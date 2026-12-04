import Buffer from 'bare-buffer'
import { type ObfuscateDiagnostic, type ObfuscateOptions } from '.'

interface ObfuscateModuleOptions extends ObfuscateOptions {
  /**
   * The type of the module, as a bundle header would record it. Defaults to the type its extension
   * implies.
   */
  type?: string | null
}

interface ObfuscateModuleResult {
  /** The obfuscated source, or the source as it was for a file that is not obfuscated. */
  source: Buffer
  /** The extension to store the module with, which is that of `url`. */
  extension: string
}

/**
 * Obfuscate the module at `url` with `source`, as `obfuscate()` obfuscates a module of a bundle.
 * `url` seeds the module as the key of a module of a bundle does, so the same seed, URL and source
 * always obfuscate the same way. A file that a bundle would leave untouched is returned as it is.
 * @throws {SyntaxError} the module cannot be parsed. The error has a `diagnostics` property listing
 * every problem found.
 */
declare function obfuscateModule(
  url: URL | string,
  source: Buffer | Uint8Array | string,
  opts?: ObfuscateModuleOptions
): ObfuscateModuleResult

declare namespace obfuscateModule {
  export { type ObfuscateModuleOptions, type ObfuscateModuleResult, type ObfuscateDiagnostic }
}

export = obfuscateModule
