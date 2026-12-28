using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.Storage.FileSystem;
using Windows.Win32.System.Ioctl;

namespace Ferrolight.Win32;

/// <summary>
/// The drives built into this PC, which the core indexes beside the user folder
/// (ADR 0001). A USB or network drive is not one of them, nor is a letter given
/// to a folder or made up by a sync app: those are indexed only if the person
/// adds them.
/// </summary>
public static unsafe class BuiltInDrives
{
    /// <summary>The top folder of each, such as <c>C:\</c> and <c>D:\</c>.</summary>
    public static IEnumerable<string> Folders() =>
        DriveInfo.GetDrives()
            .Where(drive => drive.DriveType == DriveType.Fixed && Bus(drive.Name) is { } bus && IsBuiltIn((int)bus))
            .Select(drive => drive.Name);

    /// <summary>
    /// Whether a drive Windows calls fixed is inside the PC, by how it is
    /// attached, a <c>STORAGE_BUS_TYPE</c>: Windows calls a USB disk fixed too, and
    /// one that is a file or on another computer.
    /// </summary>
    public static bool IsBuiltIn(int bus) => (STORAGE_BUS_TYPE)bus is not (
        STORAGE_BUS_TYPE.BusTypeUsb or STORAGE_BUS_TYPE.BusType1394 or STORAGE_BUS_TYPE.BusTypeiScsi
        or STORAGE_BUS_TYPE.BusTypeVirtual or STORAGE_BUS_TYPE.BusTypeFileBackedVirtual);

    /// <summary>
    /// How the drive whose top folder is <paramref name="root"/> is attached; null if no
    /// disk answers, as for a drive a sync app makes up. The drive is opened with
    /// no access, which needs no administrator, and nothing on it is read.
    /// </summary>
    private static STORAGE_BUS_TYPE? Bus(string root)
    {
        using var drive = PInvoke.CreateFile(
            $@"\\.\{root[0]}:", 0, FILE_SHARE_MODE.FILE_SHARE_READ | FILE_SHARE_MODE.FILE_SHARE_WRITE,
            null, FILE_CREATION_DISPOSITION.OPEN_EXISTING, 0, null);
        if (drive.IsInvalid)
        {
            return null;
        }
        var query = new STORAGE_PROPERTY_QUERY
        {
            PropertyId = STORAGE_PROPERTY_ID.StorageDeviceProperty,
            QueryType = STORAGE_QUERY_TYPE.PropertyStandardQuery,
        };
        // The descriptor is followed by the disk's own names, which are not read.
        const int Room = 1024;
        var answer = stackalloc byte[Room];
        uint written;
        var answered = PInvoke.DeviceIoControl(
            (HANDLE)drive.DangerousGetHandle(), PInvoke.IOCTL_STORAGE_QUERY_PROPERTY, &query, (uint)sizeof(STORAGE_PROPERTY_QUERY),
            answer, Room, &written, null);
        return answered && written >= sizeof(STORAGE_DEVICE_DESCRIPTOR) ? ((STORAGE_DEVICE_DESCRIPTOR*)answer)->BusType : null;
    }
}
