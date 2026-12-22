"""Use an in-memory stand-in, never touch a developer's real credentials."""
from pathlib import Path
import sys
import tempfile
from threading import Event
import unittest

from unittest.mock import patch

import os
from desktop import PublicationUnknownError, CommittedCleanupError, Desktop, publish
from shachofen import Shachofen

api = Shachofen(Path(sys.argv.pop(1)).resolve(strict=True))


class Memory:
    def __init__(self):
        self.items = {}

    def set_password(self, service, name, value):
        self.items[service, name] = value

    def delete_password(self, service, name):
        del self.items[service, name]

    def get_password(self, service, name):
        return self.items.get((service, name))


class Files(unittest.TestCase):
    def test_unknown_link(self):
        link = os.link
        for committed in (False, True):
            def uncertain(src, dst):
                if committed:
                    link(src, dst)
                raise OSError("no acknowledgement")

            with tempfile.TemporaryDirectory() as root:
                store = Memory()
                path = Path(root, "output")
                with patch("desktop.os.link", uncertain), self.assertRaises(PublicationUnknownError) as ctx:
                    Desktop(api, store, "test").encrypt(b"test", path, Event())
                self.assertIsNone(ctx.exception.committed)
                self.assertIn(("test", ctx.exception.identifier), store.items)
                self.assertIsInstance(ctx.exception.__cause__, OSError)
                self.assertEqual(path.exists(), committed)

    def test_cancel_during_store(self):
        stop = Event()

        class CancelStore(Memory):
            def set_password(self, *args):
                super().set_password(*args)
                stop.set()

        store = CancelStore()
        with tempfile.TemporaryDirectory() as root:
            with self.assertRaises(InterruptedError):
                Desktop(api, store, "test").encrypt(b"test", Path(root, "a"), stop)
            self.assertFalse(store.items)
            self.assertFalse(list(Path(root).iterdir()))

    def test_cleanup_after_commit_and_collision(self):
        stop, store = Event(), Memory()
        with tempfile.TemporaryDirectory() as root:
            a, b = Path(root, "a"), Path(root, "b")
            with patch.object(Path, "unlink", side_effect=PermissionError()):
                with self.assertRaises(CommittedCleanupError) as failure:
                    Desktop(api, store, "test").encrypt(b"demo", a, stop)
                error = failure.exception
                self.assertTrue(error.committed)
                self.assertTrue(error.temporary_path.samefile(a))
                with self.assertRaises(FileExistsError):
                    Desktop(api, store, "test").encrypt(b"other", a, stop)
            self.assertEqual(list(store.items), [("test", error.identifier)])
            error.temporary_path.unlink()
            Desktop(api, store, "test").decrypt(error.identifier, a.read_bytes(), b, stop)
            self.assertEqual(b.read_bytes(), b"demo")

    def test_files(self):
        stop = Event()
        worker = Desktop(api, Memory(), "test")
        with tempfile.TemporaryDirectory() as root:
            a, b = Path(root, "a"), Path(root, "b")
            name = worker.encrypt(b"demo", a, stop)
            wire = a.read_bytes()
            with self.assertRaises(FileExistsError):
                worker.encrypt(b"new", a, stop)
            self.assertEqual(list(worker.store.items), [("test", name)])
            self.assertEqual(a.read_bytes(), wire)
            with self.assertRaises(RuntimeError):
                worker.decrypt(name, wire[:-1], b, stop)
            self.assertFalse(b.exists())
            worker.decrypt(name, wire, b, stop)
            with self.assertRaises(FileExistsError):
                publish(b, b"oops", stop)
            self.assertEqual(b.read_bytes(), b"demo")
            stop.set()
            with self.assertRaises(InterruptedError):
                publish(Path(root, "c"), b"cancelled", stop)
            self.assertEqual(set(Path(root).iterdir()), {a, b})


if __name__ == "__main__":
    unittest.main()
