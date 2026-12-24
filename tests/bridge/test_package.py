from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from zipfile import ZipFile

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'bridge-mod'))
import package


class BridgePackageTests(unittest.TestCase):
    def test_targets_and_background_payload(self):
        with TemporaryDirectory() as root:
            for channel in package.CHANNELS:
                path = Path(root) / "bridge.zip"
                package.build(channel, path)
                first = path.read_bytes()
                package.build(channel, path)
                self.assertEqual(first, path.read_bytes())
                with ZipFile(path) as archive:
                    self.assertIsNone(archive.testzip())
                    self.assertEqual(archive.namelist(), [package.ARCHIVE, "INSTALL.txt"])
                    self.assertIn(b"\nTextChatServerBridge\n", archive.read("INSTALL.txt"))
                    data = archive.read(package.ARCHIVE)
                extracted = Path(root) / "bridge.ba2"
                package.extract(path, channel, extracted)
                self.assertEqual(extracted.read_bytes(), data)
                other = "prod" if channel == "dev" else "dev"
                with self.assertRaisesRegex(ValueError, "channel"):
                    package.extract(path, other, extracted)

    def test_background_child(self):
        source = (package.ROOT / "TextChatServerBridge.hx").read_text()
        self.assertIn("textChatServerBridgeMarker", source)
        for symbol in ["fcmServerBridgeMarker", "fcmChatWidgetMarker", "KeyboardEvent", "MouseEvent"]:
            self.assertNotIn(symbol, source)

    def test_storage_responses_use_gfx_reader(self):
        source = (package.ROOT / 'TextChatBridgeStorage.hx').read_text()
        self.assertNotIn('haxe.Json.parse', source)
        self.assertIn('TextChatJson.parse', source)

    def test_session_policy_does_not_decode_or_retain_native_payloads(self):
        state = (package.ROOT / 'TextChatBridgeState.hx').read_text()
        self.assertIn('observe(observation:TextChatRosterObservation)', state)
        self.assertIn('menu(observation:TextChatMenuObservation)', state)
        self.assertNotIn('data:Dynamic', state)
        self.assertNotIn('provider:Dynamic', state)
        self.assertNotIn('GetDataFromClient', state)
        self.assertNotIn('rows[i]', state)

    def test_reader_uses_native_accepted_split_not_rejected_unified_decoder(self):
        reader = (package.ROOT / 'TextChatHudRosterReader.hx').read_text()
        payload = reader.split('public function payload(', 1)[1].split('function remember(', 1)[0]
        self.assertIn('TextChatRoster.readNames(key, data, localName)', payload)
        self.assertIn('readAuxiliary(', payload)
        self.assertNotIn('switch key', payload)
        self.assertNotIn('TextChatRoster.readNative(', reader)
        self.assertNotIn('data:Dynamic, signature:', reader)
        self.assertNotIn('previous.data', reader)


if __name__ == '__main__': unittest.main()
