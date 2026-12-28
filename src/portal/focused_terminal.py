# SPDX-License-Identifier: MIT
"""Exit 0 only for a focused AT-SPI terminal in the active window.
Never query text, window titles or accessible names. Invoked with python -I.
"""
import sys
import gi

gi.require_version('Atspi', '2.0')
from gi.repository import Atspi, GLib


def children(obj, limit):
    for index in range(min(limit, obj.get_child_count())):
        child = obj.get_child_at_index(index)
        if child is not None:
            yield child


def terminal():
    Atspi.set_timeout(100, 100)
    for app in children(Atspi.get_desktop(0), 128):
        try:
            for window in children(app, 32):
                if not window.get_state_set().contains(Atspi.StateType.ACTIVE):
                    continue
                stack = [(window, False)]
                for _ in range(400):
                    if not stack:
                        break
                    obj, inside = stack.pop()
                    inside = inside or obj.get_role() == Atspi.Role.TERMINAL
                    if obj.get_state_set().contains(Atspi.StateType.FOCUSED):
                        if inside:
                            return True
                    # Terminal contents and document text are never fetched.
                    stack.extend((child, inside) for child in children(obj, 64))
        except GLib.Error:
            continue  # application/window disappeared
    return False


sys.exit(0 if terminal() else 1)
