// Private UUID-named pasteboard only. No text reads or conditional clear.
import AppKit
import Foundation

func check(_ ok: Bool) {
    guard ok else {
        FileHandle.standardError.write(Data("Named pasteboard proof failed\n".utf8))
        exit(1)
    }
}

func publish(_ board: NSPasteboard) {
    let item = NSPasteboardItem()
    check(item.setString("Synthetic DeepHatch fixture", forType: .string))
    for marker in ["org.nspasteboard.ConcealedType", "org.nspasteboard.TransientType"] {
        check(item.setData(Data(), forType: NSPasteboard.PasteboardType(marker)))
    }
    // This only starts the test write on the disposable board.
    board.clearContents()
    check(board.writeObjects([item]))
}

let args = CommandLine.arguments
let id: UUID
if args.count == 1 {
    id = UUID()
} else if args.count == 3, args[1] == "replace", let parsed = UUID(uuidString: args[2]) {
    id = parsed
} else {
    exit(2)
}
let board = NSPasteboard(name: NSPasteboard.Name("org.deephatch.proof." + id.uuidString))
if args.count == 1 {
    defer { board.releaseGlobally() }
    publish(board)
    let initial = board.changeCount
    let child = Process()
    child.executableURL = URL(fileURLWithPath: args[0])
    child.arguments = ["replace", id.uuidString]
    try child.run()
    child.waitUntilExit()
    check(child.terminationStatus == 0 && board.changeCount != initial)
    let types = board.types ?? []
    for marker in ["org.nspasteboard.ConcealedType", "org.nspasteboard.TransientType"] {
        check(types.contains(NSPasteboard.PasteboardType(marker)))
    }
    print("PASS: named macOS pasteboard ownership changed with identical synthetic content")
} else {
    publish(board)
}
