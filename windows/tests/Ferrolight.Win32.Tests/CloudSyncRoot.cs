using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.Storage.CloudFilters;
using Windows.Win32.Storage.FileSystem;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;

namespace Ferrolight.Win32.Tests;

/// <summary>
/// A cloud sync root made with the Cloud Files API, as OneDrive makes one,
/// writing down each time Windows asks it to fetch a file's contents, and
/// leaving each ask unanswered. As in the core's test of the same idea, it is
/// run by another process than the one reading its files (this test program
/// again, running <see cref="OwnIconCloudTests.Cloud_sync_app"/>), as OneDrive
/// runs apart from the apps that read its files.
/// </summary>
internal sealed unsafe class CloudSyncRoot : IDisposable
{
    private static readonly Guid ProviderId = new("5f0c6a1e-8a2b-4d7c-9e41-f3c27b9d0a12");
    private static string? s_log;

    private readonly string _path;
    private readonly CF_CONNECTION_KEY _key;

    private CloudSyncRoot(string path, CF_CONNECTION_KEY key)
    {
        _path = path;
        _key = key;
    }

    /// <summary>
    /// Registers and connects a sync root at the folder at <paramref name="path"/>,
    /// writing each fetch to the file at <paramref name="log"/>, a line each; null
    /// with Windows' answer in <paramref name="refused"/> if Windows refuses.
    /// </summary>
    public static CloudSyncRoot? Make(string path, string log, out string refused)
    {
        s_log = log;
        refused = "";
        fixed (char* name = "Ferrolight test")
        fixed (char* version = "1")
        fixed (byte* identity = "ferrolight-test"u8)
        {
            var registration = new CF_SYNC_REGISTRATION
            {
                StructSize = (uint)sizeof(CF_SYNC_REGISTRATION),
                ProviderName = name,
                ProviderVersion = version,
                SyncRootIdentity = identity,
                SyncRootIdentityLength = 15,
                ProviderId = ProviderId,
            };
            var policies = new CF_SYNC_POLICIES
            {
                StructSize = (uint)sizeof(CF_SYNC_POLICIES),
                Hydration = new CF_HYDRATION_POLICY { Primary = CF_HYDRATION_POLICY_PRIMARY.CF_HYDRATION_POLICY_FULL },
                // Every placeholder is made by the sync app itself, so no listing is ever fetched.
                Population = new CF_POPULATION_POLICY { Primary = CF_POPULATION_POLICY_PRIMARY.CF_POPULATION_POLICY_ALWAYS_FULL },
                InSync = CF_INSYNC_POLICY.CF_INSYNC_POLICY_NONE,
                HardLink = CF_HARDLINK_POLICY.CF_HARDLINK_POLICY_NONE,
                PlaceholderManagement = CF_PLACEHOLDER_MANAGEMENT_POLICY.CF_PLACEHOLDER_MANAGEMENT_POLICY_DEFAULT,
            };
            var registered = PInvoke.CfRegisterSyncRoot(path, registration, policies, CF_REGISTER_FLAGS.CF_REGISTER_FLAG_NONE);
            if (registered.Failed)
            {
                refused = $"CfRegisterSyncRoot: 0x{registered.Value:x8}";
                return null;
            }
        }
        ReadOnlySpan<CF_CALLBACK_REGISTRATION> callbacks =
        [
            new() { Type = CF_CALLBACK_TYPE.CF_CALLBACK_TYPE_FETCH_DATA, Callback = &FetchData },
            new() { Type = CF_CALLBACK_TYPE.CF_CALLBACK_TYPE_NONE },
        ];
        var connected = PInvoke.CfConnectSyncRoot(path, callbacks, null, CF_CONNECT_FLAGS.CF_CONNECT_FLAG_NONE, out var key);
        if (connected.Failed)
        {
            PInvoke.CfUnregisterSyncRoot(path);
            refused = $"CfConnectSyncRoot: 0x{connected.Value:x8}";
            return null;
        }
        return new CloudSyncRoot(path, key);
    }

    /// <summary>Makes a placeholder named <paramref name="name"/> in the sync root of a file of <paramref name="size"/> bytes, none of them on the computer.</summary>
    public void Placeholder(string name, long size)
    {
        fixed (char* relative = name)
        fixed (char* folder = _path)
        fixed (byte* identity = "id"u8)
        {
            const long Time = 133_000_000_000_000_000;
            var info = new CF_PLACEHOLDER_CREATE_INFO
            {
                RelativeFileName = relative,
                FsMetadata = new CF_FS_METADATA
                {
                    BasicInfo = new FILE_BASIC_INFO
                    {
                        CreationTime = Time,
                        LastAccessTime = Time,
                        LastWriteTime = Time,
                        ChangeTime = Time,
                        FileAttributes = (uint)FILE_FLAGS_AND_ATTRIBUTES.FILE_ATTRIBUTE_NORMAL,
                    },
                    FileSize = size,
                },
                FileIdentity = identity,
                FileIdentityLength = 2,
                Flags = CF_PLACEHOLDER_CREATE_FLAGS.CF_PLACEHOLDER_CREATE_FLAG_MARK_IN_SYNC,
            };
            var made = PInvoke.CfCreatePlaceholders(folder, &info, 1, CF_CREATE_FLAGS.CF_CREATE_FLAG_NONE, null);
            if (made.Failed || info.Result.Failed)
            {
                throw new InvalidOperationException($"CfCreatePlaceholders: 0x{made.Value:x8}, 0x{info.Result.Value:x8}");
            }
        }
    }

    public void Dispose()
    {
        PInvoke.CfDisconnectSyncRoot(_key);
        PInvoke.CfUnregisterSyncRoot(_path);
    }

    [UnmanagedCallersOnly(CallConvs = [typeof(CallConvStdcall)])]
    private static void FetchData(CF_CALLBACK_INFO* info, CF_CALLBACK_PARAMETERS* parameters)
    {
        // Left unanswered: whoever asked fails after Windows' timeout.
        try
        {
            if (s_log is string log)
            {
                File.AppendAllText(log, $"data {new string(info->NormalizedPath.Value)}{Environment.NewLine}");
            }
        }
        catch (IOException)
        {
        }
    }
}
