// Writes mimiq.json next to an installer signed with minisign: what the app reads to know that there
// is a newer version (crates/state/src/update.rs).
//
//   node installer/windows/manifest.mjs <installer> <version> <url of the installer>
import { readFileSync, writeFileSync } from 'node:fs'
import { basename, dirname, join } from 'node:path'

const [installer, version, url] = process.argv.slice(2)
// The app only reads Unix line ends.
const signature = readFileSync(`${installer}.minisig2`, 'utf8').replaceAll('\r\n', '\n')

// The app would refuse the signature of another file: better know it now.
if (!signature.includes(`\tfile:${basename(installer)}\t`)) {
  throw new Error(`The signature is not of ${basename(installer)}`)
}

const manifest = { version, url, signature }
writeFileSync(join(dirname(installer), 'mimiq.json'), `${JSON.stringify(manifest, null, 2)}\n`)
