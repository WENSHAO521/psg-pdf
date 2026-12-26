#!/usr/bin/env python3
"""Install and use the Android package on an emulator (docs/android.md, "Testing").

    packaging/android/emulator_test.py <package with the test key.apk> [--api 35] [--running]

Starts an emulator (or uses the running one), then does what a user does: opens a PDF from another
app and from Android's own file screen, scrolls, types on the on-screen keyboard, saves, prints,
turns the phone, unfolds it. Touches are real ones, through Android; what they did is read from the
interface's own control channel. It fails if a step doesn't get its result, if Panopage stops, or if
it logs an internal error. Pictures and the system log go to emulator-out/ for looking at.
"""

import argparse
import hashlib
import json
import os
import pathlib
import re
import socket
import subprocess
import sys
import time

APP = "com.panoramascholarly.psgpdf"
SDK = pathlib.Path(os.environ["ANDROID_HOME"])
OUT = pathlib.Path("emulator-out")

# Name, pixels, density: the screens the interface has to fit, upright. Each is tried on its side too.
SCREENS = [
    ("small-phone", 720, 1280, 320),  # 360 x 640 points
    ("phone", 1080, 2400, 420),  # 411 x 914
    ("large-phone", 1440, 3120, 560),  # 411 x 891, at twice the pixels
    ("fold-closed", 904, 2316, 420),  # 344 x 882
    ("fold-open", 1812, 2176, 420),  # 690 x 829
    ("small-tablet", 1200, 1920, 320),  # 600 x 960
    ("tablet", 1600, 2560, 320),  # 800 x 1280
    ("split-screen", 1080, 1150, 420),  # the upper half of a phone
]


class Failed(Exception):
    pass


def adb(*args, binary=False, check=True):
    done = subprocess.run([SDK / "platform-tools/adb", *args], capture_output=True, timeout=300)
    if check and done.returncode:
        raise Failed(f"adb {' '.join(map(str, args))}: {done.stderr.decode(errors='replace')}")
    return done.stdout if binary else done.stdout.decode(errors="replace")


def shell(command, **options):
    return adb("shell", command, **options)


def wait(what, check, seconds=20):
    """Calls `check` until it gives something true; that is the answer."""
    end = time.monotonic() + seconds
    while True:
        found = check()
        if found:
            return found
        if time.monotonic() > end:
            raise Failed(f"{what}: not within {seconds} s")
        time.sleep(0.5)


class App:
    """The running Panopage: asked over its control channel, touched through Android."""

    def __init__(self):
        self.stream = None
        self.pictures = 0
        self.errors = 0

    def connect(self):
        def try_once():
            try:
                end = json.loads(shell(f"cat /data/data/{APP}/files/control.json"))
                adb("forward", "tcp:47500", f"tcp:{end['port']}")
                self.stream = socket.create_connection(("127.0.0.1", 47500), timeout=60).makefile("rw", encoding="utf-8")
                return self.ask("auth", token=end["token"])
            except (ValueError, KeyError, OSError, Failed):
                return None

        wait("the interface starts", try_once, 90)

    def ask(self, method, **params):
        self.stream.write(json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}) + "\n")
        self.stream.flush()
        line = self.stream.readline()
        if not line:
            raise Failed(f"{method}: Panopage closed the connection")
        answer = json.loads(line)
        if "error" in answer:
            raise Failed(f"{method} {params}: {answer['error']['message']}")
        return answer["result"]

    def state(self):
        return self.ask("ui.state")

    def widgets(self, **which):
        return self.ask("ui.inspect", limit=2000, **which)["widgets"]

    def named(self, label):
        """The widget with exactly this name that can be clicked, if it is there."""
        return next((w for w in self.widgets(query=label) if w.get("label") == label and w.get("clickable") and w.get("enabled")), None)

    def points(self):
        """The window in the interface's points, and pixels per point."""
        window = self.state()["window"]
        width, _ = screen()
        return window["width"], window["height"], width / window["width"]

    def tap(self, label):
        widget = wait(f"“{label}” shows", lambda: self.named(label))
        self.tap_rect(widget["rect"])

    def tap_rect(self, rect):
        scale = self.points()[2]
        x, y, w, h = box(rect)
        shell(f"input tap {round((x + w / 2) * scale)} {round((y + h / 2) * scale)}")

    def picture(self, name):
        self.pictures += 1
        (OUT / f"{self.pictures:02}-{name}.png").write_bytes(adb("exec-out", "screencap", "-p", binary=True))

    def describe(self):
        """What the interface says it shows, for a step that failed."""
        try:
            print("state:", json.dumps(self.state())[:3000], file=sys.stderr)
            print("to press:", ", ".join(w.get("label") or "" for w in self.widgets() if w.get("clickable"))[:3000], file=sys.stderr)
        except (Failed, OSError, ValueError, KeyError) as problem:
            print(f"it doesn't answer: {problem}", file=sys.stderr)

    def check_alive(self):
        if not shell(f"pidof {APP}", check=False).strip():
            raise Failed("Panopage isn't running")
        errors = log().count("internal error")
        if errors > self.errors:
            self.errors = errors
            raise Failed("Panopage logged an internal error")


def box(rect):
    """A rectangle from the control channel (two corners) as x, y, width, height."""
    left, top, right, bottom = rect
    return left, top, right - left, bottom - top


def log():
    """What Panopage and Android's crash reports said."""
    lines = (OUT / "log.txt").read_text(errors="replace").splitlines() if (OUT / "log.txt").exists() else []
    return "\n".join(line for line in lines if re.search(r" (RustStdoutStderr|Panopage|AndroidRuntime|DEBUG|libc) *:", line))


def screen():
    """The display as it is turned now, in pixels."""
    found = re.search(r"cur=(\d+)x(\d+)", shell("dumpsys window displays"))
    return int(found[1]), int(found[2])


def find_android(text):
    """Where something of Android's own screens with this text is, if it is there."""
    shell("rm -f /sdcard/ui.xml; uiautomator dump /sdcard/ui.xml", check=False)
    for node in shell("cat /sdcard/ui.xml", check=False).split(">"):
        if f'text="{text}"' in node or f'content-desc="{text}"' in node:
            found = re.search(r'bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', node)
            return found and tuple(map(int, found.groups()))
    return None


def tap_box(edges):
    left, top, right, bottom = edges
    shell(f"input tap {(left + right) // 2} {(top + bottom) // 2}")


def tap_android(text, seconds=20):
    tap_box(wait(f"Android shows “{text}”", lambda: find_android(text), seconds))


def sample_pdf():
    """Twelve pages of text."""
    pages, objects = 12, []
    kids = " ".join(f"{4 + 2 * i} 0 R" for i in range(pages))
    objects += [
        "<< /Type /Catalog /Pages 2 0 R >>",
        f"<< /Type /Pages /Count {pages} /Kids [{kids}] >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ]
    for page in range(1, pages + 1):
        lines = "".join(f"(Page {page}, line {line} of the sample.) ' " for line in range(1, 31))
        text = f"BT /F1 28 Tf 60 740 Td (Panopage {page}) Tj /F1 12 Tf 20 TL {lines}ET"
        objects.append(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] "
            f"/Resources << /Font << /F1 3 0 R >> >> /Contents {3 + 2 * page} 0 R >>"
        )
        objects.append(f"<< /Length {len(text)} >>\nstream\n{text}\nendstream")
    data, offsets = b"%PDF-1.7\n", []
    for number, body in enumerate(objects, 1):
        offsets.append(len(data))
        data += f"{number} 0 obj\n{body}\nendobj\n".encode()
    table = len(data)
    data += f"xref\n0 {len(objects) + 1}\n0000000000 65535 f \n".encode()
    data += b"".join(b"%010d 00000 n \n" % offset for offset in offsets)
    return data + f"trailer << /Size {len(objects) + 1} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n".encode()


def start_emulator(api, extra):
    image = f"system-images;android-{api};google_apis;x86_64"
    tools = SDK / "cmdline-tools/latest/bin"
    # The two tools look for it in different places when XDG_CONFIG_HOME is set.
    os.environ["ANDROID_AVD_HOME"] = str((OUT / "avd").absolute())
    (OUT / "avd").mkdir(exist_ok=True)
    subprocess.run([tools / "sdkmanager", "--install", "emulator", "platform-tools", image], input=b"y\n" * 50, stdout=subprocess.DEVNULL, check=True)
    subprocess.run([tools / "avdmanager", "create", "avd", "--force", "-n", "panopage", "-k", image, "-d", "pixel_5"], input=b"no\n", check=True)
    options = f"-no-window -no-audio -no-boot-anim -no-snapshot -no-metrics -memory 4096 {extra}".split()
    emulator = subprocess.Popen(
        [SDK / "emulator/emulator", "-avd", "panopage", *options], stdout=open(OUT / "emulator.log", "w"), stderr=subprocess.STDOUT
    )

    def started():
        if emulator.poll() is not None:
            raise Failed(f"the emulator stopped: {(OUT / 'emulator.log').read_text()[-3000:]}")
        return adb("shell", "getprop sys.boot_completed", check=False).strip() == "1"

    wait("Android starts", started, 400)
    return emulator


def prepare(app, package):
    adb("install", "-r", package)
    shell(f"pm clear {APP}")
    adb("root")  # to read the control file and Panopage's own folder
    adb("wait-for-device")
    for scale in ("window_animation_scale", "transition_animation_scale", "animator_duration_scale"):
        shell(f"settings put global {scale} 0")
    shell("settings put system accelerometer_rotation 0")
    adb("logcat", "-c")
    # Kept as it comes: a dead emulator has none to give.
    subprocess.Popen([SDK / "platform-tools/adb", "logcat"], stdout=open(OUT / "log.txt", "w"), stderr=subprocess.DEVNULL)
    (OUT / "sample.pdf").write_bytes(sample_pdf())
    adb("push", OUT / "sample.pdf", "/sdcard/Download/sample.pdf")
    start(app)


def start(app):
    shell(f"am force-stop {APP}; rm -f /data/data/{APP}/files/control.json")
    shell("wm size reset; wm density reset; settings put system user_rotation 0")
    shell(f"am start -W -n {APP}/.MainActivity --ez control true")
    app.connect()
    app.ask("ui.set", key="language", value="en")


def from_another_app(app):
    time.sleep(2)
    app.picture("home")
    shell("am start -W -a android.intent.action.VIEW_DOWNLOADS")
    tap_android("sample.pdf", 40)

    def in_front():
        if APP in resumed():
            return True
        # Android asks which app, when there is another one for PDFs.
        for answer in ("Panopage", "Just once"):
            found = find_android(answer)
            if found:
                tap_box(found)
        return False

    # Panopage answers only while it is in front.
    wait("Panopage comes to the front", in_front, 40)
    wait("sample.pdf opens", lambda: (app.state().get("documents") or [{}])[0].get("name") == "sample.pdf")
    time.sleep(2)
    app.picture("document")


def scrolling(app):
    width, height = screen()
    before = app.state()["active"]["page"]
    for _ in range(3):
        shell(f"input swipe {width // 2} {height * 3 // 4} {width // 2} {height // 4} 150")
        time.sleep(1)
    wait("another page shows", lambda: app.state()["active"]["page"] > before)
    app.picture("scrolled")


def zooming(app):
    def zoom():
        return app.state()["active"]["zoom_percent"]

    fits = zoom()
    double_tap("a double tap zooms in", lambda: zoom() > fits * 1.5)
    time.sleep(1)
    app.picture("zoomed")
    double_tap("and back out", lambda: zoom() == fits)


def double_tap(what, done):
    """Taps the middle of the screen twice. Each `input tap` is a process of its own, which on a slow
    emulator starts too late or too early for a double tap: then again, a little further apart."""
    width, height = screen()
    tap = f"input tap {width // 2} {height // 2}"
    for apart in (0, 0.05, 0.1, 0.15, 0.2, 0, 0.05, 0.1):
        shell(f"{tap} & sleep {apart}; {tap}; wait")
        time.sleep(1.5)
        if done():
            print(f"   double tap: started {apart} s apart")
            return
    raise Failed(f"{what}: not in 8 tries")


def highlighting(app):
    app.tap("Comments")
    app.tap("Highlight")
    active = app.state()["active"]
    # A line of text in the page that begins on the screen.
    left, top, right, bottom = next(p["rect"] for p in active["pages_on_screen"] if p["rect"][1] >= active["viewport"][1])
    scale = app.points()[2]
    y = round((top + (bottom - top) * 0.2) * scale)
    start_x, end_x = (round((left + (right - left) * part) * scale) for part in (0.15, 0.4))
    shell(f"input swipe {start_x} {y} {end_x} {y} 600")
    time.sleep(1)
    app.picture("highlighted")
    wait("the document has changes", lambda: app.state()["documents"][0]["dirty"])
    app.tap("Read")


def typing(app):
    app.tap("Search")
    field = wait("the search field has the focus", lambda: next((w for w in app.widgets(role="TextInput") if w.get("focused")), None))
    app.tap_rect(field["rect"])
    wait("the keyboard shows", keyboard_shown)
    for _ in range(12):
        time.sleep(0.4)
        if not keyboard_shown():
            raise Failed("the keyboard went away by itself")
    app.picture("keyboard")
    width, height = screen()
    # The middle of a keyboard's upper letter rows, whatever its layout.
    for x, y in ((0.35, 0.74), (0.55, 0.74), (0.45, 0.80)):
        shell(f"input tap {round(width * x)} {round(height * y)}")
        time.sleep(0.5)
    typed = wait("the keyboard's letters arrive", lambda: next((w["value"] for w in app.widgets(role="TextInput") if w.get("value")), None))
    print(f"   typed: {typed}")
    app.picture("typed")
    shell("input keyevent KEYCODE_BACK")
    wait("Back puts the keyboard away", lambda: not keyboard_shown())
    shell("input keyevent KEYCODE_BACK")
    wait("Back closes the search", lambda: not app.state()["active"]["find_open"])


def all_tools(app):
    """The list opens and stays as it is: no keyboard that comes and goes."""
    app.tap("Tools")
    time.sleep(1)
    if app.named("Expand all tools"):
        app.tap("Expand all tools")
        app.tap("Tools")
    seen = []
    end = time.monotonic() + 12
    while time.monotonic() < end:
        frame = shell("dumpsys window InputMethod | grep -m1 -E 'mFrame|frame=' || true").strip()[:90]
        seen.append((keyboard_shown(), frame))
    app.picture("all-tools")
    changes = [now for before, now in zip(seen, seen[1:]) if before != now]
    print(f"   {len(seen)} looks, {len(changes)} changes, first {seen[0]}, last {seen[-1]}")
    if len(changes) > 2 or seen[-1][0]:
        raise Failed(f"the keyboard comes and goes over the tools: {len(changes)} changes")
    app.tap("Read")


def keyboard_shown():
    return "mInputShown=true" in shell("dumpsys input_method")


def saving(app):
    def document():
        return next(d for d in app.state()["documents"] if d["active"])

    if "/test/" in document()["path"]:
        from_another_app(app)
    before = hashlib.sha256((OUT / "sample.pdf").read_bytes()).hexdigest()
    if not document()["dirty"]:
        app.ask("ui.command", id="page.rotate")
    app.tap("Save")
    wait("the document in Downloads changes", lambda: before not in shell("sha256sum /sdcard/Download/sample.pdf"))
    app.picture("saved")


def picking(app):
    app.tap("Menu")
    app.tap("Open…")
    tap_android("sample.pdf", 40)
    wait("the picked document opens", lambda: app.state()["active"] and APP in resumed())
    time.sleep(2)
    app.picture("picked")


def sharing(app):
    app.tap("Share")
    wait("Android's list of apps shows", lambda: "hooser" in resumed(), 30)
    time.sleep(2)
    app.picture("share")
    shell("input keyevent KEYCODE_BACK")
    wait("and closes", lambda: APP in resumed())


def going_back(app):
    app.ask("ui.command", id="app.preferences")
    wait("Preferences opens", lambda: app.state()["dialog"])
    shell("input keyevent KEYCODE_BACK")
    wait("Back closes Preferences", lambda: not app.state()["dialog"])
    shell("input keyevent KEYCODE_BACK")
    wait("Back goes Home", lambda: app.state()["home"])
    app.picture("home-again")


def returning(app):
    shell("input keyevent KEYCODE_HOME")
    time.sleep(2)
    shell(f"am start -W -n {APP}/.MainActivity")
    time.sleep(3)
    app.picture("returned")


def every_screen(app):
    failed = []
    for name, across, down, density in SCREENS:
        shell(f"wm size {across}x{down}; wm density {density}")
        for turned in (0, 1):
            shell(f"settings put system user_rotation {turned}")
            try:
                check_screen(app, f"{name}{'-turned' if turned else ''}", (down, across) if turned else (across, down))
            except Failed as problem:
                print(f"   {problem}", flush=True)
                failed.append(name)
                if app.state()["dialog"]:
                    shell("input keyevent KEYCODE_BACK")
    if failed:
        raise Failed(f"screens: {', '.join(failed)}")


def printing(app):
    app.ask("ui.command", id="print.dialog")
    app.tap("Print")
    wait("Android's print screen shows", lambda: "printspooler" in resumed(), 40)
    time.sleep(3)
    app.picture("print-screen")
    shell("input keyevent KEYCODE_BACK")
    wait("and closes", lambda: APP in resumed())


def updating(app):
    downloads = f"/data/data/{APP}/files/.cache/psg-pdf/downloads"

    def installer():
        return "packageinstaller" in resumed()

    def buttons():
        try:
            shell("uiautomator dump /sdcard/ui.xml")
            return re.findall(r'text="([^"]+)"', shell("cat /sdcard/ui.xml"))
        except Failed:
            return []

    app.ask("ui.set", key="beta_updates", value="true")
    app.tap("Menu")
    time.sleep(1)
    app.picture("update-menu")
    app.ask("ui.command", id="help.check_updates")
    wait("a newer version is offered", lambda: app.named("UPDATE"), 60)
    app.picture("update-offer")
    app.tap("UPDATE")
    time.sleep(3)
    app.picture("update-downloading")
    wait("Android's installer opens", installer, 300)
    time.sleep(2)
    app.picture("update-permission")
    print("   ", shell(f"ls -la {downloads}"), buttons())
    tap_android("Settings")
    time.sleep(3)
    app.picture("update-allow")
    tap_android("Allow from this source")
    time.sleep(1)
    shell("input keyevent KEYCODE_BACK")
    time.sleep(3)
    app.picture("update-installer")
    print("   after allowing:", resumed(), buttons())
    if installer():
        tap_android("Cancel")
    time.sleep(2)
    if not app.stream or APP not in resumed():
        print("   Panopage was closed by the permission")
        start(app)
        app.ask("ui.command", id="help.check_updates")
    wait("the update is still offered", lambda: app.named("UPDATE"), 60)
    # A package changed after the download is refused.
    package = shell(f"ls {downloads} | grep apk$").strip()
    shell(f"cp {downloads}/{package} /data/local/tmp/kept; echo x >> {downloads}/{package}")
    app.tap("UPDATE")
    time.sleep(6)
    app.picture("update-tampered")
    print("   tampered:", [w["label"] for w in app.widgets() if "changed" in (w.get("label") or "")], resumed())
    # A newer version with this copy's own key takes its place.
    owner = shell(f"stat -c %u {downloads}").strip()
    newer = next(pathlib.Path("dist/release").glob("*beta.9000-*x86_64*.apk"))
    adb("push", newer, "/data/local/tmp/swap.apk")
    shell(f"cp /data/local/tmp/swap.apk {downloads}/swap.apk; chown {owner}:{owner} {downloads}/swap.apk; restorecon {downloads}/swap.apk")
    app.tap("UPDATE")
    wait("Android's installer opens again", installer, 300)
    time.sleep(3)
    app.picture("update-again")
    print("   ", buttons())
    tap_android("Update")
    wait("the new version is in place", lambda: "versionName=0.21.1-beta.9000" in shell(f"dumpsys package {APP}"), 90)
    time.sleep(3)
    app.picture("update-done")
    print("   ", buttons(), resumed())
    tap_android("Open")
    time.sleep(8)
    app.picture("update-open")
    print("   ", resumed(), "alive" if shell(f"pidof {APP}").strip() else "not running")
    start(app)


# What each step is, and whether it needs a document open.
STEPS = [
    ("updating", lambda app: updating(app), False),
    ("a PDF from another app", from_another_app, False),
    ("scrolling", scrolling, True),
    ("zooming", zooming, True),
    ("highlighting", highlighting, True),
    ("the list of tools", all_tools, True),
    ("typing", typing, True),
    ("saving back to the document", saving, True),
    ("Android's own file screen", picking, True),
    ("sharing", sharing, True),
    ("Back, from a dialog and from a document", going_back, True),
    ("leaving and coming back", returning, False),
    ("printing", printing, True),
    ("every screen", every_screen, True),
]


def run_steps(app):
    """Every step, also after one fails, each with Panopage in the state it needs. The names of those that failed."""
    failed = []
    for name, step, needs_document in STEPS:
        print(f"== {name}", flush=True)
        try:
            if needs_document and not app.state()["active"]:
                open_document(app)
            step(app)
            app.check_alive()
        except (Failed, OSError, ValueError, KeyError, TypeError) as problem:
            print(f"FAILED: {name}: {problem}", file=sys.stderr, flush=True)
            failed.append(name)
            app.picture("failed")
            app.describe()
            start(app)
    return failed


def open_document(app):
    """The sample as an earlier step left it, or a copy in Panopage's folder."""
    folder = f"/data/data/{APP}/files/documents/test"
    owner = shell(f"stat -c %u /data/data/{APP}/files").strip()
    shell(f"mkdir -p {folder} && cp /sdcard/Download/sample.pdf {folder}/ && chown -R {owner}:{owner} {folder} && restorecon -R {folder}")
    app.ask("ui.open", path=f"{folder}/sample.pdf")
    wait("the document opens", lambda: app.state()["active"])
    time.sleep(1)


def resumed():
    """The screen in front."""
    return shell("dumpsys activity activities | grep -i resumed", check=False)


def check_screen(app, name, pixels):
    """The document, Preferences and the Print dialog on one screen: nothing to press is off it."""
    wait(f"{name}: Android turns", lambda: screen() == pixels)

    def settled():
        first = app.state()["window"]
        time.sleep(1)
        width, height = first["width"], first["height"]
        return first == app.state()["window"] and abs(width / height - pixels[0] / pixels[1]) < 0.02

    wait(f"{name}: the interface follows", settled)
    app.picture(name)
    for command in (None, "app.preferences", "print.dialog"):
        if command:
            app.ask("ui.command", id=command)
            wait(f"{name}: {command} opens", lambda: app.state()["dialog"])
            time.sleep(1)
            app.picture(f"{name}-{command.split('.')[1]}")
        off = outside(app, command)
        if off:
            raise Failed(f"{name}: off the screen: {', '.join(off)}")
        if command:
            shell("input keyevent KEYCODE_BACK")
            wait(f"{name}: Back closes it", lambda: not app.state()["dialog"])
    app.check_alive()


def outside(app, command):
    """What must always be reachable and isn't wholly on the screen."""
    width, height, _ = app.points()
    # A phone's bars, or a tablet's.
    bars = ["Home", "Search", "Read", "Tools"] if min(width, height) < 480 else ["Home", "Save", "Next page", "Zoom in"]
    needed = {None: bars, "app.preferences": ["OK"], "print.dialog": ["Print", "Cancel"]}[command]
    off = []
    for label in needed:
        found = [w for w in app.widgets(query=label) if (w.get("label") or "").split(" (")[0] == label and w.get("clickable")]
        inside = [w for w in found if (b := box(w["rect"]))[0] >= 0 and b[1] >= 0 and b[0] + b[2] <= width + 1 and b[1] + b[3] <= height + 1]
        if not inside:
            off.append(label)
    return off


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("package")
    parser.add_argument("--api", default="35")
    parser.add_argument("--running", action="store_true", help="use the emulator or device that is connected")
    parser.add_argument("--emulator", default="-gpu swiftshader", help="more options for the emulator")
    options = parser.parse_args()
    OUT.mkdir(exist_ok=True)
    print(f"emulator options: {options.emulator}", flush=True)
    emulator = None if options.running else start_emulator(options.api, options.emulator)
    app = App()
    try:
        prepare(app, options.package)
        failed = run_steps(app)
        print(f"failed: {', '.join(failed)}" if failed else "every step passed", flush=True)
        if failed:
            print(log()[-6000:], file=sys.stderr)
        return 1 if failed else 0
    except (Failed, OSError, ValueError, subprocess.SubprocessError) as problem:
        print(f"FAILED: {problem}", file=sys.stderr)
        if emulator and emulator.poll() is not None:
            print(f"the emulator itself stopped ({emulator.returncode}):\n{(OUT / 'emulator.log').read_text()[-6000:]}", file=sys.stderr)
        else:
            print(log()[-6000:], file=sys.stderr)
        return 1
    finally:
        if emulator:
            emulator.kill()


if __name__ == "__main__":
    sys.exit(main())
