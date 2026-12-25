import CryptoKit
import Foundation

// Verify the release archive against the same public key that ships in Info.plist.
let args = CommandLine.arguments
if args.count == 4,
   let key = Data(base64Encoded: args[1]),
   let signature = Data(base64Encoded: args[2]),
   let publicKey = try? Curve25519.Signing.PublicKey(rawRepresentation: key),
   let archive = try? Data(contentsOf: URL(fileURLWithPath: args[3]), options: .mappedIfSafe),
   publicKey.isValidSignature(signature, for: archive) {
    exit(EXIT_SUCCESS)
}
FileHandle.standardError.write(Data("The archive signature does not match the public update key.\n".utf8))
exit(EXIT_FAILURE)
