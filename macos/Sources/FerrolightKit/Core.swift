import FerrolightCore

/// The Rust core, reached through its C-compatible boundary (ADR 0004).
public enum Core {
    /// The boundary version this interface was written against.
    public static let expectedABIVersion: UInt32 = 1

    /// The boundary version the linked core reports.
    public static var abiVersion: UInt32 {
        ferrolight_abi_version()
    }
}
