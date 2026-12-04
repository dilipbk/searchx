using Windows.Win32;
using Windows.Win32.NetworkManagement.IpHelper;

namespace Ferrolight.Win32;

/// <summary>
/// The TCP connections a process has open, over IPv4 and IPv6. The self-check
/// uses it to show the app opened none: Ferrolight makes no network request but
/// the two ADR 0006 allows, and neither happens unless the person asks.
/// </summary>
public static unsafe class NetworkConnections
{
    private const uint IPv4 = 2;
    private const uint IPv6 = 23;

    /// <summary>How many TCP connections and listeners process <paramref name="processId"/> owns.</summary>
    public static int CountFor(int processId) => Count(IPv4, processId) + Count(IPv6, processId);

    private static int Count(uint family, int processId)
    {
        uint size = 0;
        PInvoke.GetExtendedTcpTable(null, &size, false, family, TCP_TABLE_CLASS.TCP_TABLE_OWNER_PID_ALL, 0);
        var buffer = new byte[size + 1024];
        fixed (byte* table = buffer)
        {
            size = (uint)buffer.Length;
            if (PInvoke.GetExtendedTcpTable(table, &size, false, family, TCP_TABLE_CLASS.TCP_TABLE_OWNER_PID_ALL, 0) != 0)
            {
                throw new InvalidOperationException("Windows did not list the TCP connections.");
            }
            var count = 0;
            if (family == IPv4)
            {
                var rows = (MIB_TCPTABLE_OWNER_PID*)table;
                var row = &rows->table;
                for (var i = 0; i < rows->dwNumEntries; i++)
                {
                    if (((MIB_TCPROW_OWNER_PID*)row)[i].dwOwningPid == (uint)processId)
                    {
                        count++;
                    }
                }
            }
            else
            {
                var rows = (MIB_TCP6TABLE_OWNER_PID*)table;
                var row = &rows->table;
                for (var i = 0; i < rows->dwNumEntries; i++)
                {
                    if (((MIB_TCP6ROW_OWNER_PID*)row)[i].dwOwningPid == (uint)processId)
                    {
                        count++;
                    }
                }
            }
            return count;
        }
    }
}
