import AppKit
import XCTest

@testable import FerrolightKit

/// The Commands the app hands to the core, and how each is run on this Mac.
/// Nothing is run here: running one would lock, sleep or restart the machine
/// the tests run on. The tests check what would be run, and that it is there.
final class CommandsTests: XCTestCase {
    func testTheSixCommandsAreHandedToTheCoreByTheirMacOSNames() {
        XCTAssertEqual(
            SystemCommand.items.map(\.name),
            ["Lock Screen", "Sleep", "Restart", "Shut Down", "Empty Trash", "Toggle Dark Mode"])
        XCTAssertEqual(
            SystemCommand.items.map(\.locator),
            ["lock-screen", "sleep", "restart", "shut-down", "empty-trash", "toggle-dark-mode"])
    }

    func testRestartShutDownAndEmptyTrashAskFirstAndTheOthersRunAtOnce() {
        XCTAssertEqual(
            SystemCommand.allCases.filter { $0.confirmation != nil },
            [.restart, .shutDown, .emptyTrash])
    }

    func testEachQuestionSaysWhatReturnWillDo() {
        XCTAssertEqual(
            SystemCommand.restart.confirmation,
            SystemCommand.Confirmation(
                question: "Restart now?", hint: "Press Return again to restart, Esc to cancel"))
        XCTAssertEqual(
            SystemCommand.shutDown.confirmation,
            SystemCommand.Confirmation(
                question: "Shut down now?",
                hint: "Press Return again to shut down, Esc to cancel"))
        XCTAssertEqual(
            SystemCommand.emptyTrash.confirmation,
            SystemCommand.Confirmation(
                question: "Empty the Trash?",
                hint: "Press Return again to empty it, Esc to cancel"))
    }

    func testACommandIsReadBackFromTheResultTheCoreGaveForIt() {
        let sleep = SearchResult(name: "Sleep", locator: "sleep", kind: .command, tier: .exactName)
        let app = SearchResult(
            name: "Sleep", locator: "/Applications/Sleep.app", kind: .app, tier: .exactName)
        let unknown = SearchResult(
            name: "Log Out", locator: "log-out", kind: .command, tier: .exactName)

        XCTAssertEqual(SystemCommand(sleep), .sleep)
        XCTAssertNil(SystemCommand(app))
        XCTAssertNil(SystemCommand(unknown))
    }

    func testACommandThatFailedSaysWhatFailedAndWhereElseToDoIt() throws {
        for command in SystemCommand.allCases {
            let failure = try XCTUnwrap(ActionFailure.of(command))
            XCTAssertTrue(failure.what.hasPrefix("Couldn't "), failure.what)
            XCTAssertTrue(failure.why.hasPrefix("macOS could not do it. Try "), failure.why)
        }
        XCTAssertEqual(ActionFailure.of(.emptyTrash)?.what, "Couldn't empty the Trash")
    }

    func testACommandMacOSDidNotAllowNamesTheSettingAndOneThePersonCancelledSaysNothing() {
        let refused = "execution error: Not authorized to send Apple events to Finder. (-1743)"
        XCTAssertEqual(
            ActionFailure.of(.emptyTrash, said: refused)?.why,
            "Allow Ferrolight in System Settings, Privacy & Security, Automation")
        XCTAssertNil(
            ActionFailure.of(.emptyTrash, said: "execution error: User canceled. (-128)"))
    }

    func testEachCommandHasASymbolThisMacCanDraw() {
        for command in SystemCommand.allCases {
            XCTAssertNotNil(
                NSImage(systemSymbolName: command.symbol, accessibilityDescription: nil),
                "\(command): \(command.symbol)")
        }
    }

    func testEachCommandIsRunByAProgramThatIsThereOrByTheLockFunction() {
        for command in SystemCommand.allCases {
            switch CommandRunner.invocation(for: command) {
            case .lockScreen:
                // Found, never called.
                XCTAssertNotNil(CommandRunner.lockScreenFunction(), "\(command)")
            case .program(let path, _):
                XCTAssertTrue(FileManager.default.isExecutableFile(atPath: path), "\(command): \(path)")
            }
        }
    }

    func testEveryCommandIsAvailableOnThisMac() {
        for command in SystemCommand.allCases {
            XCTAssertTrue(CommandRunner.isAvailable(command), "\(command)")
        }
    }

    func testOnlyLockScreenIsRunInsideTheApp() {
        XCTAssertEqual(CommandRunner.invocation(for: .lockScreen), .lockScreen)
        XCTAssertEqual(CommandRunner.invocation(for: .sleep), .program("/usr/bin/pmset", ["sleepnow"]))
    }

    /// The AppleScript of every Command run through `osascript` compiles:
    /// `osacompile` reads it, with the dictionaries of the apps it talks to,
    /// without sending them anything.
    func testEachAppleScriptCompiles() throws {
        let folder = try TempFolder("command-scripts")
        for command in SystemCommand.allCases {
            guard case .program(let path, let arguments) = CommandRunner.invocation(for: command),
                path == "/usr/bin/osascript"
            else { continue }
            XCTAssertEqual(arguments.first, "-e", "\(command)")
            let script = try XCTUnwrap(arguments.last)
            let compiler = Process()
            compiler.executableURL = URL(fileURLWithPath: "/usr/bin/osacompile")
            compiler.arguments = ["-o", folder.at("\(command.rawValue).scpt"), "-e", script]
            let errors = Pipe()
            compiler.standardError = errors
            try compiler.run()
            let deadline = Date().addingTimeInterval(60)
            while compiler.isRunning, Date() < deadline {
                Thread.sleep(forTimeInterval: 0.05)
            }
            if compiler.isRunning {
                compiler.terminate()
                XCTFail("\(command): osacompile still running after 60 s")
                continue
            }
            let said = String(
                decoding: errors.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
            XCTAssertEqual(compiler.terminationStatus, 0, "\(command): \(script)\n\(said)")
        }
    }
}
