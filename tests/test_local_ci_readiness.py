import json
from pathlib import Path, PurePosixPath
import posixpath
import subprocess
import sys
import unittest
from unittest.mock import Mock, call, patch


ROOT = Path(__file__).resolve().parents[1]
PROBE = ROOT / "ci/local/host_readiness.py"
sys.path.insert(0, str(PROBE.parent))
import host_readiness as probe
sys.path.pop(0)

UUID = "11111111-1111-1111-1111-111111111111"
OTHER_UUID = "22222222-2222-2222-2222-222222222222"
MEMINFO = "MemTotal:     14680064 kB\nMemAvailable:    4194304 kB\n"
PRESSURE = (
    "some avg10=0.20 avg60=0.10 avg300=0.40 total=300\n"
    "full avg10=0.10 avg60=0.00 avg300=0.10 total=110\n"
)
IOSTAT = " disk0        disk4\n blk xfr msps blk xfr msps\n 90 5 99.0 99 5 99.0\n 5 1 0.5 0 0 0.0\n"


class Readiness(unittest.TestCase):
    def assert_inventory_only(self, result):
        self.assertEqual(result["scope"], "inventory_only")
        self.assertIs(result["workload_authorized"], False)
        self.assertIn("advoura_interlock_unverified", result["hold_reasons"])
        self.assertIn("workload_isolation_unverified", result["hold_reasons"])

    def test_acer_inventory_at_memory_floor_keeps_both_targets_on_one_host(self):
        with (
            patch.object(probe, "read_local", side_effect=[MEMINFO, PRESSURE]),
            patch.object(probe, "linux_docker_capacity", return_value=50 * probe.GIB),
        ):
            result = probe.collect("Linux", "x86_64", docker_root="/var/lib/docker")
        self.assert_inventory_only(result)
        self.assertEqual(result["host_profile"], "acer")
        self.assertEqual(result["planned_targets"], ["linux-amd64", "windows-amd64"])
        self.assertEqual(result["resource_status"], "within_probe_limits")
        self.assertIn("linux_docker_daemon_data_root_unverified", result["hold_reasons"])
        self.assertEqual(result["metrics"]["memory_available_bytes"]["observed"], 4 * probe.GIB)

    def test_missing_or_elevated_linux_io_pressure_holds(self):
        for pressure, hold in [
            (FileNotFoundError(), "linux_io_pressure_unavailable"),
            (PRESSURE.replace("some avg10=0.20", "some avg10=5.01"), "linux_io_some_avg10_percent_above_ceiling"),
            (PRESSURE.replace("some avg10=0.20", "some avg10=2.0").replace("full avg10=0.10", "full avg10=1.01"),
             "linux_io_full_avg10_percent_above_ceiling"),
            (PRESSURE.replace("full avg10=0.10", "full avg10=1.0"), "linux_io_pressure_unavailable"),
            (PRESSURE.splitlines()[0], "linux_io_pressure_unavailable"),
        ]:
            with self.subTest(hold=hold), patch.object(probe, "read_local", side_effect=[MEMINFO, pressure]):
                result = probe.collect("Linux", "x86_64")
                self.assert_inventory_only(result)
                self.assertEqual(result["resource_status"], "hold")
                self.assertIn(hold, result["hold_reasons"])

    def test_linux_rejects_unavailable_or_inconsistent_memory(self):
        for text in (MEMINFO.splitlines()[0], MEMINFO.replace("4194304", "99999999"), MEMINFO + MEMINFO):
            with patch.object(probe, "read_local", side_effect=[text, PRESSURE]):
                result = probe.collect("Linux", "x86_64")
            self.assertIn("linux_memory_unavailable", result["hold_reasons"])
        with patch.object(probe, "read_local", side_effect=[MEMINFO.replace("4194304", "4194303"), PRESSURE]):
            result = probe.collect("Linux", "x86_64")
        self.assertIn("memory_available_bytes_below_floor", result["hold_reasons"])

    def test_mac_reports_data_and_external_floors_with_current_io(self):
        with (
            patch.object(probe, "mac_volume", side_effect=[(15 * probe.GIB, {}), (50 * probe.GIB, {})]),
            patch.object(probe, "mac_physical_disk", side_effect=["disk0", "disk4"]),
            patch.object(probe, "command", side_effect=[b"25769803776\n",
                b"System-wide memory free percentage: 25%\n", IOSTAT.encode()]) as command,
        ):
            result = probe.collect("Darwin", "arm64", external_uuid=UUID)
        self.assert_inventory_only(result)
        self.assertEqual(result["resource_status"], "hold")
        self.assertEqual(result["planned_targets"], ["macos-arm64", "linux-arm64"])
        self.assertEqual(result["metrics"]["mac_external_uuid"], UUID)
        self.assertEqual(result["metrics"]["mac_iostat_reported_msps"], 0.5)
        self.assertIn("mac_io_pressure_unverified", result["hold_reasons"])
        self.assertEqual(command.call_args.args[-2:], ("disk0", "disk4"))

    def test_mac_holds_low_disks_and_invalid_pressure(self):
        with (
            patch.object(probe, "mac_volume", side_effect=[
                (15 * probe.GIB - 1, {}), (50 * probe.GIB - 1, {})
            ]),
            patch.object(probe, "mac_physical_disk", side_effect=["disk0", "disk4"]),
            patch.object(probe, "command", side_effect=[
                b"25769803776", b"unavailable", IOSTAT.replace("0.5", "NaN").encode()
            ]),
        ):
            result = probe.collect("Darwin", "arm64", external_uuid=UUID)
        self.assertEqual(result["resource_status"], "hold")
        for hold in ("mac_internal_free_bytes_below_floor", "mac_external_free_bytes_below_floor",
                     "mac_memory_unavailable", "mac_io_pressure_unavailable"):
            self.assertIn(hold, result["hold_reasons"])

    @patch.object(probe, "Path", PurePosixPath)
    def test_mac_rejects_drift_and_wrong_or_unmounted_volume(self):
        good = {
            "MountPoint": "/Volumes/Synthetic", "VolumeUUID": UUID, "Internal": False,
            "VirtualOrPhysical": "Physical",
            "ParentWholeDisk": "disk4",
        }
        for changed in (
            {"VolumeUUID": OTHER_UUID}, {"Internal": True}, {"MountPoint": "/"},
            {"MountPoint": "/volumes/Synthetic"},
        ):
            with (
                self.subTest(changed=changed),
                patch.object(probe, "diskutil", return_value=good | changed),
                patch.object(probe.os.path, "ismount", return_value=True),
                patch.object(probe, "free_bytes") as capacity,
                self.assertRaises(probe.Unavailable),
            ):
                probe.mac_volume(UUID, internal=False, expected_uuid=UUID)
            capacity.assert_not_called()
        with (
            patch.object(probe, "diskutil", side_effect=[good, {"VolumeUUID": OTHER_UUID}]),
            patch.object(probe.os.path, "ismount", return_value=True),
            patch.object(probe, "free_bytes", return_value=100 * probe.GIB),
            self.assertRaises(probe.Unavailable),
        ):
            probe.mac_volume(UUID, internal=False, expected_uuid=UUID)
        with (
            patch.object(probe, "diskutil", return_value=good),
            patch.object(probe.os.path, "ismount", return_value=False),
            self.assertRaises(probe.Unavailable),
        ):
            probe.mac_volume(UUID, internal=False, expected_uuid=UUID)
        with (
            patch.object(probe, "diskutil", return_value=good) as diskutil,
            patch.object(probe.os.path, "ismount", return_value=True),
            patch.object(probe, "free_bytes", return_value=50 * probe.GIB),
        ):
            self.assertEqual(
                probe.mac_volume(UUID, internal=False, expected_uuid=UUID),
                (50 * probe.GIB, good),
            )
        self.assertEqual(diskutil.call_args_list, [
            call("info", "-plist", UUID), call("info", "-plist", "/Volumes/Synthetic")
        ])

    def test_mac_uses_the_apfs_physical_store_for_io_sampling(self):
        container = {"ContainerReference": "disk5", "PhysicalStores": [{"DeviceIdentifier": "disk4s2"}]}
        with patch.object(probe, "diskutil", side_effect=[
            {"Containers": [container]}, {"ParentWholeDisk": "disk4"}
        ]) as diskutil:
            disk = probe.mac_physical_disk({"APFSContainerReference": "disk5"})
        self.assertEqual(disk, "disk4")
        self.assertEqual(diskutil.call_args_list, [
            call("apfs", "list", "-plist", "disk5"), call("info", "-plist", "disk4s2")
        ])

    def test_mac_internal_data_mount_uses_diskutil_identity(self):
        volume = {"MountPoint": probe.MAC_DATA, "VolumeUUID": UUID, "Internal": True}
        with (
            patch.object(probe, "diskutil", return_value=volume),
            patch.object(probe.os.path, "ismount", return_value=False),
            patch.object(probe, "free_bytes", return_value=15 * probe.GIB),
        ):
            self.assertEqual(
                probe.mac_volume(probe.MAC_DATA, internal=True), (15 * probe.GIB, volume)
            )

    def test_read_only_and_invalid_filesystem_capacity_are_held(self):
        read_only = 1
        for sample in (
            Mock(f_flag=read_only, f_bavail=100, f_blocks=100, f_frsize=4096),
            Mock(f_flag=0, f_bavail=101, f_blocks=100, f_frsize=4096),
        ):
            fake_os = Mock(ST_RDONLY=read_only, statvfs=Mock(return_value=sample))
            with (
                patch.object(probe, "os", fake_os),
                self.assertRaises(probe.Unavailable),
            ):
                probe.free_bytes("/Volumes/Synthetic")
            fake_os.statvfs.assert_called_once_with("/Volumes/Synthetic")

    def test_mac_missing_uuid_never_searches_for_an_arbitrary_external_volume(self):
        with (
            patch.object(probe, "mac_volume", return_value=(20 * probe.GIB, {})) as volume,
            patch.object(probe, "command", side_effect=FileNotFoundError),
        ):
            result = probe.collect("Darwin", "arm64")
        volume.assert_called_once_with(probe.MAC_DATA, internal=True)
        self.assertIn("mac_external_uuid_required", result["hold_reasons"])
        self.assertIn("mac_io_pressure_unavailable", result["hold_reasons"])

    def test_stdin_entry_point_emits_json_without_starting_a_probe_on_an_unknown_host(self):
        fixture = "import platform\nplatform.system = lambda: 'SyntheticUnknown'\n"
        completed = subprocess.run(
            [sys.executable, "-B", "-"], input=fixture + PROBE.read_text(), text=True,
            capture_output=True, check=True, timeout=10,
        )
        result = json.loads(completed.stdout)
        self.assert_inventory_only(result)
        self.assertIn("unsupported_host_platform", result["hold_reasons"])


class LinuxDockerPath(unittest.TestCase):
    MOUNTS = (
        "42 10 8:1 / / rw,relatime - ext4 /dev/sda1 rw\n"
        "45 42 259:2 / /mnt/Local\\040Disk rw,relatime - xfs /dev/nvme0n1p2 rw\n"
    )
    PATH = "/mnt/Local Disk/docker"

    def test_backing_device_and_free_space_are_both_checked_on_the_same_fd(self):
        fake_os = Mock(
            O_PATH=0x200000, O_DIRECTORY=0x10000, O_NOFOLLOW=0x20000,
            open=Mock(side_effect=[100, 101, 102, 103]),
            fstat=Mock(return_value=Mock(st_mode=0o040755)), major=Mock(return_value=259),
            minor=Mock(return_value=2), path=posixpath,
        )
        with (
            patch.object(probe, "os", fake_os),
            patch.object(probe, "Path", PurePosixPath),
            patch.object(probe, "read_local", return_value=self.MOUNTS),
            patch.object(probe, "local_nvme") as nvme,
            patch.object(probe, "free_bytes", return_value=50 * probe.GIB) as space,
        ):
            self.assertEqual(probe.linux_docker_capacity(self.PATH), 50 * probe.GIB)
        nvme.assert_called_once_with("259:2")
        space.assert_called_once_with(103)
        self.assertEqual(fake_os.open.call_args_list[-1], call("docker", 0x230000, dir_fd=102))
        self.assertEqual(fake_os.close.call_args_list, [call(fd) for fd in range(100, 104)])

    def test_remote_and_ambiguous_mounts_fail_before_path_access(self):
        for mounts in (
            self.MOUNTS.splitlines()[1],
            self.MOUNTS.replace("- xfs", "- nfs"),
            self.MOUNTS + "46 42 259:3 / /mnt/Local\\040Disk rw - xfs /dev/nvme0n1p3 rw\n",
            self.MOUNTS.replace(" rw,relatime - xfs", " ro,relatime - xfs"),
        ):
            fake_os = Mock(path=posixpath)
            with (
                patch.object(probe, "os", fake_os),
                patch.object(probe, "read_local", return_value=mounts) as read_local,
                self.assertRaises(probe.Unavailable),
            ):
                probe.linux_docker_capacity(self.PATH)
            read_local.assert_called_once_with("/proc/self/mountinfo")
            fake_os.open.assert_not_called()

    def test_rejects_nvme_over_fabrics_and_virtual_block_devices(self):
        for block, transport in (("nvme0n1p2", "tcp"), ("dm-0", "pcie")):
            with (
                patch.object(probe, "Path") as path,
                patch.object(probe, "read_local", return_value=transport),
                self.assertRaises(probe.Unavailable),
            ):
                path.return_value.resolve.return_value = PurePosixPath(f"/sys/devices/{block}")
                probe.local_nvme("259:2")


class WindowsProbeContract(unittest.TestCase):
    def test_windows_script_uses_local_inventory_and_never_grants_authorization(self):
        source = (ROOT / "ci/local/windows_readiness.ps1").read_text(encoding="utf-8")
        for field in (
            "Win32_Processor", "Win32_OperatingSystem", "Win32_LogicalDisk",
            "Win32_PerfFormattedData_PerfDisk_LogicalDisk",
            "acer_host_health_unverified_by_guest", "advoura_interlock_unverified",
            "workload_authorized = $false",
        ):
            self.assertIn(field, source)
        self.assertNotRegex(source, r"(?i)(-ComputerName|-CimSession|Invoke-Command|Invoke-WebRequest)")


if __name__ == "__main__":
    unittest.main()
