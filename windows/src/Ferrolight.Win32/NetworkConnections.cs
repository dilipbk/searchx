using System.Net;
using System.Net.Sockets;
using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.NetworkManagement.IpHelper;

namespace Ferrolight.Win32;

/// <summary>
/// The TCP connections and listeners a process has open at one moment, over
/// IPv4 and IPv6. The self-check looks at them as it goes, to show the app
/// opened none: Ferrolight makes no network request but the two ADR 0006
/// allows, and neither happens unless the person asks.
/// </summary>
public static unsafe class NetworkConnections
{
    private const uint IPv4 = 2;
    private const uint IPv6 = 23;

    /// <summary>How many TCP connections and listeners process <paramref name="processId"/> owns now.</summary>
    public static int CountFor(int processId) => Count(IPv4, (uint)processId) + Count(IPv6, (uint)processId);

    /// <summary>
    /// How many TCP connections to <paramref name="address"/>, an IPv4 address,
    /// any process has open now, Windows' own included: a connection Windows
    /// makes to reach a file share is owned by the System process.
    /// </summary>
    public static int CountTo(IPAddress address)
    {
        if (address.AddressFamily != AddressFamily.InterNetwork)
        {
            throw new ArgumentException("Only IPv4 addresses are looked for.", nameof(address));
        }
        // As the table keeps it: the address's bytes in network order, read as one number.
        var remote = BitConverter.ToUInt32(address.GetAddressBytes());
        var table = Table(IPv4);
        fixed (byte* start = table)
        {
            var rows = (MIB_TCPTABLE_OWNER_PID*)start;
            var count = 0;
            foreach (var row in rows->table.AsSpan((int)rows->dwNumEntries))
            {
                if (row.dwRemoteAddr == remote)
                {
                    count++;
                }
            }
            return count;
        }
    }

    private static int Count(uint family, uint processId)
    {
        var table = Table(family);
        fixed (byte* start = table)
        {
            if (family == IPv4)
            {
                var rows = (MIB_TCPTABLE_OWNER_PID*)start;
                return Owned(rows->table.AsSpan((int)rows->dwNumEntries), processId, static row => row.dwOwningPid);
            }
            var rows6 = (MIB_TCP6TABLE_OWNER_PID*)start;
            return Owned(rows6->table.AsSpan((int)rows6->dwNumEntries), processId, static row => row.dwOwningPid);
        }
    }

    /// <summary>Windows' table of TCP connections for <paramref name="family"/>, asked for again with more room if it grew in between.</summary>
    private static byte[] Table(uint family)
    {
        uint size = 0;
        PInvoke.GetExtendedTcpTable(null, &size, false, family, TCP_TABLE_CLASS.TCP_TABLE_OWNER_PID_ALL, 0);
        for (var attempt = 0; attempt < 5; attempt++)
        {
            var buffer = new byte[Math.Max(size, 4)];
            fixed (byte* table = buffer)
            {
                size = (uint)buffer.Length;
                var result = PInvoke.GetExtendedTcpTable(table, &size, false, family, TCP_TABLE_CLASS.TCP_TABLE_OWNER_PID_ALL, 0);
                if (result == 0)
                {
                    return buffer;
                }
                if (result != (uint)WIN32_ERROR.ERROR_INSUFFICIENT_BUFFER)
                {
                    throw new InvalidOperationException($"Windows did not list the TCP connections (error {result}).");
                }
            }
        }
        throw new InvalidOperationException("Windows' list of TCP connections kept growing while it was read.");
    }

    private static int Owned<TRow>(ReadOnlySpan<TRow> rows, uint processId, Func<TRow, uint> owner)
    {
        var owned = 0;
        foreach (var row in rows)
        {
            if (owner(row) == processId)
            {
                owned++;
            }
        }
        return owned;
    }
}
