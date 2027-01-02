// Test-only. Keeps a Merlin under test from ever becoming the frontmost app,
// so it can't take the keyboard from whoever is using the Mac. The harness
// compiles this into a dylib and injects it with DYLD_INSERT_LIBRARIES into
// the test instance's browser process only (merlin_e2e.py). The same two calls
// Chromium's headless mode makes, and the deleted browser_tests shim made:
// a background process type, then a prohibited activation policy once AppKit
// has registered the app (which can undo the first call).
//
// Works only on builds without the hardened runtime, which Merlin's ad-hoc
// signed releases are.

#include <dlfcn.h>
#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>
#import <WebKit/WebKit.h>
#import <QuartzCore/QuartzCore.h>
#import <CoreLocation/CoreLocation.h>
#import <objc/runtime.h>
#import <objc/message.h>
#include <crt_externs.h>
#include <stdlib.h>
#include <string.h>

static WKWebView* VideoFixtureView(NSView* view, BOOL includeHidden) {
  if (!includeHidden && (view.isHidden || (view.layer && view.layer.opacity == 0))) return nil;
  if ([view isKindOfClass:WKWebView.class]) {
    WKWebView* web = (WKWebView*)view;
    return [web.URL.host isEqualToString:@"wk.localhost"] &&
           [web.URL.path isEqualToString:@"/wkvideo"] && !web.loading ? web : nil;
  }
  for (NSView* child in view.subviews) {
    WKWebView* web = VideoFixtureView(child, includeHidden);
    if (web) return web;
  }
  return nil;
}

// Drive the test's window and WebKit video without activating the app.
static void WatchPictureInPictureWindow(NSString* path) {
  __block __weak NSWindow* browserWindow = nil;
  [NSTimer scheduledTimerWithTimeInterval:0.05 repeats:YES block:^(NSTimer* timer) {
    NSString* action = [NSString stringWithContentsOfFile:path
                                                encoding:NSUTF8StringEncoding
                                                   error:nil];
    const BOOL geometry = [action isEqualToString:@"geometry"];
    if (geometry || [action isEqualToString:@"play"]) {
      for (NSWindow* window in NSApp.orderedWindows) {
        WKWebView* view = VideoFixtureView(window.contentView, geometry);
        if (!view) continue;
        if (geometry) {
          NSRect origin = [window convertRectToScreen:[view convertRect:view.bounds toView:nil]];
          [NSStringFromRect(origin) writeToFile:[path stringByAppendingString:@".result"]
                                     atomically:YES encoding:NSUTF8StringEncoding error:nil];
          [NSFileManager.defaultManager removeItemAtPath:path error:nil];
          return;
        }
        // WebKit's host JavaScript evaluation supplies transient activation.
        [view callAsyncJavaScript:@"await document.getElementById('v').play()"
                        arguments:@{} inFrame:nil inContentWorld:WKContentWorld.pageWorld
                completionHandler:^(id result, NSError* error) {
          if (error) NSLog(@"WebKit video fixture: %@", error);
        }];
        [NSFileManager.defaultManager removeItemAtPath:path error:nil];
        return;
      }
      return;
    } else if ([action isEqualToString:@"hide"]) {
      if (!browserWindow) {
        for (NSWindow* window in NSApp.orderedWindows) {
          if (window.visible && window.level == NSNormalWindowLevel) {
            browserWindow = window;
            break;
          }
        }
      }
      if (!browserWindow) return;
      [browserWindow orderOut:nil];
    } else if ([action isEqualToString:@"show"] && browserWindow) {
      [browserWindow orderFrontRegardless];
    } else {
      return;
    }
    [NSFileManager.defaultManager removeItemAtPath:path error:nil];
  }];
}

// Find a control by its accessible label, or a native view by its class suffix.
static NSView* FindTestView(NSView* root, NSString* label) {
  if (((root.isAccessibilityElement || [root isKindOfClass:NSTextField.class]) &&
       [root.accessibilityLabel isEqualToString:label]) ||
      [NSStringFromClass(root.class) hasSuffix:label]) return root;
  for (NSView* child in root.subviews) {
    NSView* match = FindTestView(child, label);
    if (match) return match;
  }
  return nil;
}

// A shell-call can answer even when the buttons are clipped. Only press OK
// if the compact prompt's response field and both actions are on screen.
static BOOL AnswerVisibleGpuiPrompt(NSWindow* window);

static void AnswerVisiblePrompt(void) {
  [NSTimer scheduledTimerWithTimeInterval:0.1 repeats:YES block:^(NSTimer* timer) {
    for (NSWindow* window in NSApp.windows) {
      if (AnswerVisibleGpuiPrompt(window)) {
        [timer invalidate];
        return;
      }
      // WebKit uses an AppKit sheet. With unbounded informativeText even
      // its buttons can be thousands of points outside the display.
      NSWindow* sheet = window.attachedSheet;
      if (sheet && sheet.visible) {
        NSView* response = FindTestView(sheet.contentView, @"Your response");
        NSTextView* message = (NSTextView*)FindTestView(sheet.contentView, @"NSTextView");
        if (!response || !message.enclosingScrollView ||
            NSHeight(message.bounds) <= NSHeight(message.enclosingScrollView.documentVisibleRect) ||
            !NSContainsRect(window.frame, sheet.frame)) continue;
        NSButton* ok = (NSButton*)sheet.defaultButtonCell.controlView;
        if ([ok isKindOfClass:NSButton.class] && ok.enabled && [ok.title isEqual:@"OK"]) {
          [ok performClick:nil];
          [timer invalidate];
          return;
        }
      }
      NSView* root = FindTestView(window.contentView, @"RCTRootView");
      if (!root) continue;
      BOOL wasHidden = root.hidden;
      root.hidden = NO;
      BOOL visible = YES;
      for (NSString* label in @[@"Your response", @"Cancel", @"OK"]) {
        NSView* view = FindTestView(root, label);
        if (!view || !NSContainsRect(view.visibleRect, NSInsetRect(view.bounds, 1, 1))) {
          visible = NO;
          break;
        }
      }
      NSView* ok = visible ? FindTestView(root, @"OK") : nil;
      if (ok.isAccessibilityEnabled && [ok accessibilityPerformPress]) [timer invalidate];
      root.hidden = wasHidden;
    }
  }];
}

// The interface's own pointer handling, on the window's real views: what a
// press at a point would hit, real presses posted to the window, and the
// pointer resting on a control and leaving it. The React root is shown while
// it works, as Chromium hides it in a window launched with -j. Commands, one
// at a time, in the file:
//   probe X Y      "drag" (the window's drag region), "label:<accessible label
//                  of the nearest labelled view>", or "none:<class of the view hit>"
//   click X Y      a left press and release there
//   rightclick X Y (GPUI) a secondary click for context menus
//   find LABEL     "X Y W H" of the control with that accessible label
//   glass          (GPUI) one "X Y W H GROUPED STYLE INTERACTIVE TINT" per
//                  visible AppKit glass view, none, or reduced when
//                  accessibility settings suppress all glass. Style is 0 for
//                  regular and 1 for clear, and TINT is how much colour it
//                  holds, 0 to 1. Missing getters return -1.
//   glass blur     "X Y W H ALPHA" for each active in-window popover material
//   selected LABEL (GPUI) the selected child's accessible label, or none
//   hover LABEL MS the pointer rests on that control's middle for MS ms, then
//                  leaves the window
//   move X Y       (GPUI) the pointer rests at that point; at -1 -1 it leaves
//   leave X Y      (GPUI) the pointer carried out of the window to that point
//                  beside it, told as the view's tracking area tells it
//   scroll X Y DY [DX [PHASE]] (GPUI) a trackpad's scroll there; negative DY
//                  is down, negative DX is right; PHASE (began, changed,
//                  ended) makes it a step of a two-finger gesture
//   drag X1 Y1 X2 Y2 [MS] (GPUI) a press carried from one point to another,
//                  held there MS ms before it lets go
//   dragwait X1 Y1 X2 Y2 (GPUI) the same gesture, answering after mouse-up
//   droplink X Y MS URL [leave] (GPUI) a link dragged in from another app,
//                  held at that point for MS ms, then let go (or taken away)
//   pageclick X Y [shift] (GPUI) a click sent through the window, to reach a
//                  page there
//   pagelink X Y [URL] (GPUI) the WebKit page there tells of the link under the
//                  pointer, or without a URL that the pointer has left it
//   clipboard      the text last copied, on the instance's own clipboard
//   windowdrags    how many times a press has gone on to drag the window
//   type TEXT      (GPUI) TEXT typed, a key at a time, into what has focus
//   key NAME       (GPUI) one key: up, down, tab, return, escape or backspace,
//                  "cmd-" before it for ⌘
//   hold LETTER MS (GPUI) ⌘ and that letter held for MS ms, then the letter let
//                  go as the app gets it from macOS
//   press MODS CODE (GPUI) a whole key, down and let go, by its code, through
//                  the app: "press none 36", "press ctrl-alt-shift-cmd 90"
//   shortcut KEYS  (GPUI) one or more strokes through the host NSWindow,
//                  e.g. "ctrl-down tab shift-tab ctrl-up". "cmd-down" and
//                  "cmd-up" hold Command alone. "tab-down" and
//                  "tab-up" leave time to inspect a held Tab, and "hold-"
//                  before a stroke repeats it as a held key does.
//   tab-latency TITLE  time from pressing Tab to TITLE being highlighted
//   t-latency TITLE    time to handle T and to highlight TITLE, with Control down
//   front on|off   a page with the keyboard hears key equivalents, as only a
//                  page in the frontmost window does; this one never is
//   responder      the class with keyboard focus in the host window
//   shot PATH      a picture of the window, page and all, for looking at
//   texts          every piece of text drawn, one per line (a tooltip's too)
//   increment LABEL, decrement LABEL (GPUI) VoiceOver's step on that control
//   unlabelled     (GPUI) each control VoiceOver would speak without a name,
//                  as "<role> X Y W H" a line, or none
//   pick TITLE     the next pop-up menu chooses the item with that title
//                  (in a submenu too); without one it closes unchosen
//   menu           the last pop-up menu, an item a line: "✓ " when ticked,
//                  " (off)" when disabled, " [symbol]" with an image,
//                  "-" a separator, submenus indented two spaces; or none
//   dragged        the files the last drag out of the window carried, one
//                  path per line, or none; the drag itself is declined
//   snap H PATH    the window's top H points, drawn into a PNG at PATH
// X and Y are points from the window's top left. The answer goes in <file>.result.
// The pointer is the instance's own: NSEvent's mouseLocation and the window
// under it are answered here, never from the real pointer, and the shell's
// hover check (RCTView ardia_markHoverDirty) sends the enters and leaves as it
// would when layout or the pointer moves.
static NSPoint TestPointer = {-100000, -100000};
static NSInteger TestPointerWindow = 0;

// The files a drag out of the window would have handed to macOS. The test
// instance never starts the drag itself: a session would wait on the real
// pointer, which is someone else's.
static NSMutableArray<NSString*>* DraggedFiles = nil;

// The last pop-up menu, as the "menu" verb lists it, and the item the next
// one chooses ("pick"). The menu is never tracked on screen: that would
// wait on the real pointer.
static NSMutableArray<NSString*>* ShownMenu = nil;
static NSString* MenuPick = nil;

static NSMenuItem* DescribeMenu(NSMenu* menu, NSString* indent, NSString* pick) {
  NSMenuItem* found = nil;
  for (NSMenuItem* item in menu.itemArray) {
    if (item.isSeparatorItem) {
      [ShownMenu addObject:[indent stringByAppendingString:@"-"]];
      continue;
    }
    NSMutableString* line = [NSMutableString stringWithString:indent];
    if (item.state == NSControlStateValueOn) [line appendString:@"✓ "];
    [line appendString:item.title];
    if (!item.isEnabled) [line appendString:@" (off)"];
    if (item.image) [line appendString:@" [symbol]"];
    [ShownMenu addObject:line];
    if (!found && pick && item.isEnabled && !item.hasSubmenu && [item.title isEqualToString:pick]) found = item;
    if (item.hasSubmenu) {
      NSMenuItem* inner = DescribeMenu(item.submenu, [indent stringByAppendingString:@"  "], pick);
      found = found ?: inner;
    }
  }
  return found;
}

// The test instance's own clipboard: what a test copies never replaces what
// the person running it has copied.
static NSPasteboard* TestClipboard(void) {
  static NSPasteboard* board;
  if (!board) board = [NSPasteboard pasteboardWithUniqueName];
  return board;
}

// How many times the window has been handed to macOS to drag. The test
// instance never starts that drag: it would follow the real pointer.
static NSInteger WindowDrags;

// What AppKit tells a view about a drag from another app.
@interface TestDrag : NSObject
@property(strong) NSPasteboard* draggingPasteboard;
@property(strong) NSWindow* draggingDestinationWindow;
@property NSPoint draggingLocation;
@end
@implementation TestDrag
- (NSDragOperation)draggingSourceOperationMask { return NSDragOperationCopy | NSDragOperationLink; }
- (id)draggingSource { return nil; }
- (NSInteger)draggingSequenceNumber { return 1; }
@end

static void InstallTestPointer(void) {
  method_setImplementation(class_getInstanceMethod(NSWindow.class, @selector(performWindowDragWithEvent:)),
      imp_implementationWithBlock(^(NSWindow* self, NSEvent* event) { WindowDrags++; }));
  method_setImplementation(class_getInstanceMethod(NSMenu.class, @selector(popUpMenuPositioningItem:atLocation:inView:)),
      imp_implementationWithBlock(^BOOL(NSMenu* self, NSMenuItem* item, NSPoint location, NSView* view) {
        ShownMenu = [NSMutableArray array];
        NSMenuItem* chosen = DescribeMenu(self, @"", MenuPick);
        MenuPick = nil;
        if (!chosen) return NO;
        [chosen.menu performActionForItemAtIndex:[chosen.menu indexOfItem:chosen]];
        return YES;
      }));
  SEL drag = @selector(beginDraggingSessionWithItems:event:source:);
  method_setImplementation(class_getInstanceMethod(NSView.class, drag),
      imp_implementationWithBlock(^id(id self, NSArray<NSDraggingItem*>* items, NSEvent* event, id source) {
        DraggedFiles = [NSMutableArray array];
        for (NSDraggingItem* item in items) {
          id writer = item.item;
          if ([writer isKindOfClass:NSURL.class] && [writer isFileURL]) [DraggedFiles addObject:[writer path]];
        }
        return nil;
      }));
  method_setImplementation(class_getClassMethod(NSEvent.class, @selector(mouseLocation)),
      imp_implementationWithBlock(^NSPoint(id self) { return TestPointer; }));
  method_setImplementation(class_getClassMethod(NSEvent.class, @selector(pressedMouseButtons)),
      imp_implementationWithBlock(^NSUInteger(id self) { return 0; }));
  SEL atPoint = @selector(windowNumberAtPoint:belowWindowWithWindowNumber:);
  Method method = class_getClassMethod(NSWindow.class, atPoint);
  IMP original = method_getImplementation(method);
  method_setImplementation(method, imp_implementationWithBlock(^NSInteger(id self, NSPoint point, NSInteger below) {
    if (NSEqualPoints(point, TestPointer)) return TestPointerWindow;
    return ((NSInteger (*)(id, SEL, NSPoint, NSInteger))original)(self, atPoint, point, below);
  }));
}

static void MoveTestPointer(NSPoint screen, NSInteger window) {
  TestPointer = screen;
  TestPointerWindow = window;
  Class view = NSClassFromString(@"RCTView");
  SEL dirty = NSSelectorFromString(@"ardia_markHoverDirty");
  if ([view respondsToSelector:dirty]) ((void (*)(id, SEL))objc_msgSend)(view, dirty);
}
// The React shell's root view, or the view the GPUI shell draws everything
// in. GPUI's controls aren't views: they are read and hit through the
// accessibility tree, as VoiceOver reads them.
static NSView* ShellRoot(NSWindow* window) {
  return FindTestView(window.contentView, @"RCTRootView") ?: FindTestView(window.contentView, @"GPUIView");
}

static BOOL IsGpuiRoot(NSView* view) { return [NSStringFromClass(view.class) isEqualToString:@"GPUIView"]; }

static NSArray* AxChildren(id element) {
  id children = [element accessibilityChildren];
  return [children isKindOfClass:NSArray.class] ? children : @[];
}

// An accessibility element's name: AccessKit gives a node's label as its title.
static NSString* AxName(id element) {
  id name = [element respondsToSelector:@selector(accessibilityTitle)] ? [element accessibilityTitle] : nil;
  if (![name isKindOfClass:NSString.class] || ![name length]) name = [element accessibilityLabel];
  return [name isKindOfClass:NSString.class] && [name length] ? name : nil;
}

static BOOL AxIsText(id element) { return [[element accessibilityRole] isEqual:NSAccessibilityStaticTextRole]; }

static id AxFind(id element, NSString* label, int depth) {
  if (depth > 64) return nil;
  for (id child in AxChildren(element)) {
    if (!AxIsText(child) && [AxName(child) isEqualToString:label]) return child;
    id match = AxFind(child, label, depth + 1);
    if (match) return match;
  }
  return nil;
}

static void AxTexts(id element, NSMutableArray<NSString*>* out, int depth) {
  if (depth > 64) return;
  for (id child in AxChildren(element)) {
    if (AxIsText(child)) {
      id words = [child accessibilityValue];
      if (![words isKindOfClass:NSString.class] || ![words length]) words = AxName(child);
      if (words) [out addObject:words];
    }
    AxTexts(child, out, depth + 1);
  }
}

// Controls VoiceOver would speak without a name: no label of their own
// and no text inside. Each as "<role> X Y W H" in `out`.
static NSRect AxFrame(id element, NSWindow* window);
static void AxUnlabelled(id element, NSWindow* window, NSMutableArray<NSString*>* out, int depth) {
  if (depth > 64) return;
  static NSSet<NSString*>* controls;
  if (!controls) {
    controls = [NSSet setWithArray:@[ NSAccessibilityButtonRole, NSAccessibilityCheckBoxRole, NSAccessibilityRadioButtonRole,
                                      NSAccessibilityPopUpButtonRole, NSAccessibilitySliderRole, NSAccessibilityTextFieldRole,
                                      NSAccessibilityMenuButtonRole, NSAccessibilityLinkRole ]];
  }
  for (id child in AxChildren(element)) {
    if ([controls containsObject:[child accessibilityRole]] && !AxName(child)) {
      NSMutableArray<NSString*>* inside = [NSMutableArray array];
      AxTexts(child, inside, depth + 1);
      if (!inside.count) {
        NSRect frame = AxFrame(child, window);
        [out addObject:[NSString stringWithFormat:@"%@ %g %g %g %g", [child accessibilityRole], NSMinX(frame), NSMinY(frame),
                                                  NSWidth(frame), NSHeight(frame)]];
      }
    }
    AxUnlabelled(child, window, out, depth + 1);
  }
}

// An element's frame in the window's content, from its top-left corner.
static NSRect AxFrame(id element, NSWindow* window) {
  NSView* content = window.contentView;
  NSRect frame = [content convertRect:[window convertRectFromScreen:[element accessibilityFrame]] fromView:nil];
  return NSMakeRect(NSMinX(frame), NSHeight(content.bounds) - NSMaxY(frame), NSWidth(frame), NSHeight(frame));
}

// GPUI keeps spare glass views hidden and hosts live ones beside its own
// view. Walk the content hierarchy to include both standalone and grouped plates.
static void CollectGlass(NSView* view, NSView* content, BOOL grouped, BOOL blur, NSMutableArray<NSString*>* out) {
  if (view.hidden || view.alphaValue <= 0 || (view.layer && view.layer.opacity <= 0)) return;
  if ([view isKindOfClass:NSClassFromString(@"NSGlassEffectView")]) {
    if (blur) return;  // Ignore any internal effects of the glass itself.
    NSRect frame = [view convertRect:view.bounds toView:content];
    if (!NSIntersectsRect(frame, content.bounds)) return;
    SEL style = NSSelectorFromString(@"style");
    SEL interactive = NSSelectorFromString(@"effectIsInteractive");
    NSInteger kind = [view respondsToSelector:style] ? ((NSInteger (*)(id, SEL))objc_msgSend)(view, style) : -1;
    int active = [view respondsToSelector:interactive] ? ((BOOL (*)(id, SEL))objc_msgSend)(view, interactive) : -1;
    SEL tint = NSSelectorFromString(@"tintColor");
    NSColor* colour = [view respondsToSelector:tint] ? ((NSColor* (*)(id, SEL))objc_msgSend)(view, tint) : nil;
    double strength = ![view respondsToSelector:tint] ? -1 : colour ? colour.alphaComponent : 0;
    [out addObject:[NSString stringWithFormat:@"%g %g %g %g %d %ld %d %.2f", NSMinX(frame),
                     NSHeight(content.bounds) - NSMaxY(frame), NSWidth(frame), NSHeight(frame), grouped, (long)kind, active,
                     strength]];
    return;
  }
  if (blur && [view isKindOfClass:NSVisualEffectView.class]) {
    NSVisualEffectView* effect = (NSVisualEffectView*)view;
    if (effect.material == NSVisualEffectMaterialPopover && effect.blendingMode == NSVisualEffectBlendingModeWithinWindow &&
        effect.state == NSVisualEffectStateActive) {
      NSRect frame = [view convertRect:view.bounds toView:content];
      if (NSIntersectsRect(frame, content.bounds)) {
        [out addObject:[NSString stringWithFormat:@"%g %g %g %g %g", NSMinX(frame),
                         NSHeight(content.bounds) - NSMaxY(frame), NSWidth(frame), NSHeight(frame), view.alphaValue]];
      }
    }
  }
  grouped = grouped || [view isKindOfClass:NSClassFromString(@"NSGlassEffectContainerView")];
  for (NSView* child in view.subviews) CollectGlass(child, content, grouped, blur, out);
}

// A mouse event at `inWindow`, as the window server would send it.
static NSEvent* PointerEvent(NSEventType kind, NSWindow* window, NSPoint inWindow) {
  BOOL down = kind == NSEventTypeLeftMouseDown || kind == NSEventTypeLeftMouseDragged || kind == NSEventTypeRightMouseDown;
  NSEvent* event = [NSEvent mouseEventWithType:kind location:inWindow modifierFlags:0
                           timestamp:NSProcessInfo.processInfo.systemUptime windowNumber:window.windowNumber
                             context:nil eventNumber:0 clickCount:kind == NSEventTypeMouseMoved ? 0 : 1
                            pressure:down ? 1 : 0];
  // GPUI reads buttonNumber, which AppKit leaves at zero on synthetic events.
  if (kind == NSEventTypeRightMouseDown || kind == NSEventTypeRightMouseUp) {
    CGEventRef right = CGEventCreateCopy(event.CGEvent);
    CGEventSetIntegerValueField(right, kCGMouseEventButtonNumber, 1);
    event = [NSEvent eventWithCGEvent:right];
    CFRelease(right);
  }
  return event;
}

// A key press for the view, as the window server would send it.
static NSEvent* KeyEvent(NSWindow* window, NSString* characters, unsigned short code, NSEventModifierFlags flags, BOOL repeat) {
  return [NSEvent keyEventWithType:NSEventTypeKeyDown location:NSZeroPoint modifierFlags:flags
                         timestamp:NSProcessInfo.processInfo.systemUptime windowNumber:window.windowNumber
                           context:nil characters:characters charactersIgnoringModifiers:characters
                         isARepeat:repeat keyCode:code];
}

// Chromium's page view declines key equivalents unless its window is key,
// which would send every shortcut down the path of a window at the back.
static BOOL PagesInFront = NO;
static void SetPagesInFront(BOOL front) {
  static dispatch_once_t once;
  PagesInFront = front;
  dispatch_once(&once, ^{
    Method method = class_getInstanceMethod(NSClassFromString(@"RenderWidgetHostViewCocoa"),
                                            NSSelectorFromString(@"isKeyTrackingWindowKey"));
    if (!method) return;
    BOOL (*original)(id, SEL) = (BOOL (*)(id, SEL))method_getImplementation(method);
    SEL name = method_getName(method);
    method_setImplementation(method, imp_implementationWithBlock(^BOOL(id self) { return PagesInFront || original(self, name); }));
  });
}

// Unlike "key", exercise the window's real shortcut routing, even while the
// test app is hidden and has no key window. Never activate or refocus it.
// A sequence in one command runs without a frame between keystrokes.
static NSString* SendShortcuts(NSWindow* window, NSArray<NSString*>* strokes) {
  static NSEventModifierFlags held = 0;
  for (NSString* stroke in strokes) {
    BOOL command = [stroke isEqual:@"cmd-down"] || [stroke isEqual:@"cmd-up"];
    if (command || [stroke isEqual:@"ctrl-down"] || [stroke isEqual:@"ctrl-up"]) {
      NSEventModifierFlags flag = command ? NSEventModifierFlagCommand : NSEventModifierFlagControl;
      held = [stroke hasSuffix:@"-down"] ? flag : 0;
      [window sendEvent:[NSEvent keyEventWithType:NSEventTypeFlagsChanged location:NSZeroPoint modifierFlags:held
                                         timestamp:NSProcessInfo.processInfo.systemUptime windowNumber:window.windowNumber
                                           context:nil characters:@"" charactersIgnoringModifiers:@"" isARepeat:NO keyCode:command ? 55 : 59]];
      continue;
    }
    NSDictionary<NSString*, NSArray*>* keys = @{
      @"cmd-a": @[@"a", @0, @(NSEventModifierFlagCommand)],
      @"cmd-s": @[@"s", @1, @(NSEventModifierFlagCommand)],
      @"cmd-t": @[@"t", @17, @(NSEventModifierFlagCommand)],
      @"cmd-k": @[@"k", @40, @(NSEventModifierFlagCommand)],
      @"cmd-z": @[@"z", @6, @(NSEventModifierFlagCommand)],
      @"alt-1": @[@"1", @18, @(NSEventModifierFlagOption)],
      @"t": @[@"t", @17, @0],
      @"z": @[@"z", @6, @0],
      @"tab": @[@"\t", @48, @0],
      @"shift-tab": @[@"\x19", @48, @(NSEventModifierFlagShift)],
      @"escape": @[@"\x1b", @53, @0],
      @"return": @[@"\r", @36, @0],
      @"left": @[@"\uF702", @123, @(NSEventModifierFlagFunction | NSEventModifierFlagNumericPad)],
      @"right": @[@"\uF703", @124, @(NSEventModifierFlagFunction | NSEventModifierFlagNumericPad)],
    };
    BOOL downOnly = [stroke isEqual:@"tab-down"], upOnly = [stroke isEqual:@"tab-up"];
    // "hold-cmd-s": the press, and the five repeats of a key held a moment.
    BOOL hold = [stroke hasPrefix:@"hold-"];
    NSArray* key = keys[downOnly || upOnly ? @"tab" : hold ? [stroke substringFromIndex:5] : stroke];
    if (!key) return [@"unknown shortcut " stringByAppendingString:stroke];
    NSEventModifierFlags flags = held | [key[2] unsignedIntegerValue];
    unsigned short code = [key[1] unsignedShortValue];
    if (!upOnly) {
      for (int press = 0; press < (hold ? 6 : 1); press++) {
        NSEvent* event = KeyEvent(window, key[0], code, flags, press > 0);
        if (!flags || ![window performKeyEquivalent:event]) [window sendEvent:event];
      }
    }
    if (!downOnly) {
      [window sendEvent:[NSEvent keyEventWithType:NSEventTypeKeyUp location:NSZeroPoint modifierFlags:flags
                                         timestamp:NSProcessInfo.processInfo.systemUptime windowNumber:window.windowNumber
                                           context:nil characters:key[0] charactersIgnoringModifiers:key[0] isARepeat:NO keyCode:code]];
    }
  }
  return @"ok";
}

// GPUI follows the pointer through the events its view's tracking area
// gets, which a background window posted to never sees: the view is told
// directly, as the tracking area would tell it.
static void MoveGpuiPointer(NSView* root, NSWindow* window, NSPoint inWindow) {
  [root mouseMoved:PointerEvent(NSEventTypeMouseMoved, window, inWindow)];
}

// The GPUI shell's prompt answered with its OK button, once its response
// field and both buttons lie wholly inside the window.
static BOOL AnswerVisibleGpuiPrompt(NSWindow* window) {
  NSView* root = FindTestView(window.contentView, @"GPUIView");
  if (!root) return NO;
  NSRect content = window.contentView.bounds;
  id ok = nil;
  for (NSString* label in @[@"Your response", @"Cancel", @"OK"]) {
    id element = AxFind(root, label, 0);
    if (!element) return NO;
    NSRect frame = AxFrame(element, window);
    if (NSIsEmptyRect(frame) || !NSContainsRect(content, NSInsetRect(frame, 1, 1))) return NO;
    ok = element;
  }
  // A question refuses answers for its first moments, and says so.
  if (![ok isAccessibilityEnabled]) return NO;
  NSRect screen = [ok accessibilityFrame];
  NSPoint point = [window convertPointFromScreen:NSMakePoint(NSMidX(screen), NSMidY(screen))];
  MoveGpuiPointer(root, window, point);
  [root mouseDown:PointerEvent(NSEventTypeLeftMouseDown, window, point)];
  [root mouseUp:PointerEvent(NSEventTypeLeftMouseUp, window, point)];
  return YES;
}

static NSWindow* ShellWindow(void) {
  for (NSWindow* window in NSApp.windows) {
    if (window.level == NSNormalWindowLevel && ShellRoot(window)) return window;
  }
  return nil;
}

// The compact window's field, which floats over every app.
static NSWindow* FieldWindow(void) {
  for (NSWindow* window in NSApp.windows) {
    if ((window.styleMask & NSWindowStyleMaskNonactivatingPanel) && window.visible && ShellRoot(window)) return window;
  }
  return nil;
}

// The compact window: the one with a way into a tab.
static NSWindow* CompactWindow(void) {
  for (NSWindow* window in NSApp.windows) {
    NSView* root = window.level == NSNormalWindowLevel ? ShellRoot(window) : nil;
    if (root && IsGpuiRoot(root) && AxFind(root, @"Open in Merlin", 0)) return window;
  }
  return nil;
}

static void CollectTexts(NSView* view, NSMutableArray<NSString*>* out) {
  if (view.hidden) return;
  // React Native macOS gives a text's words as its accessibility value.
  id words = [NSStringFromClass(view.class) isEqualToString:@"RCTTextView"] ? view.accessibilityValue : nil;
  if ([words isKindOfClass:NSString.class] && [words length]) [out addObject:words];
  for (NSView* child in view.subviews) CollectTexts(child, out);
}

// The view holding the window's focused shell field, or nil when the
// keyboard isn't in a field the shell draws. React's fields are AppKit text
// views that become first responder; GPUI's view takes the window's keys
// without becoming it, and answers for its focused field. Both answer as text
// input clients do.
static NSResponder<NSTextInputClient>* FocusedShellField(NSWindow* window) {
  Class page = NSClassFromString(@"RenderWidgetHostViewCocoa");
  for (id candidate in @[ window.firstResponder ?: NSNull.null, ShellRoot(window) ?: NSNull.null ]) {
    if (candidate == NSNull.null || (page && [candidate isKindOfClass:page])) continue;
    if (![candidate conformsToProtocol:@protocol(NSTextInputClient)]) continue;
    NSResponder<NSTextInputClient>* client = candidate;
    if (client.selectedRange.location != NSNotFound) return client;
  }
  return nil;
}

static NSString* FieldText(NSResponder<NSTextInputClient>* field) {
  return [field attributedSubstringForProposedRange:NSMakeRange(0, 4096) actualRange:NULL].string ?: @"";
}

// latency: presses ':' at the page, as the keyboard would, then 'x' once a
// field has the keyboard, and answers the milliseconds from ':' to the
// field taking keys, and from 'x' to it showing in the field.
static void MeasureKeyLatency(NSWindow* window, NSString* answer) {
  NSEvent* (^key)(NSString*, unsigned short, NSEventModifierFlags) = ^(NSString* c, unsigned short code, NSEventModifierFlags flags) {
    return [NSEvent keyEventWithType:NSEventTypeKeyDown location:NSZeroPoint modifierFlags:flags
                           timestamp:NSProcessInfo.processInfo.systemUptime windowNumber:window.windowNumber
                             context:nil characters:c charactersIgnoringModifiers:c isARepeat:NO keyCode:code];
  };
  // The test window stays in the background: the window server sends it no
  // keys, and the page view won't become first responder. The page is handed
  // ':' itself, and 'x' goes to whatever has the keyboard then.
  Class pageClass = NSClassFromString(@"RenderWidgetHostViewCocoa");
  NSMutableArray<NSView*>* queue = [NSMutableArray arrayWithObject:window.contentView];
  NSView* page = nil;
  while (queue.count && !page) {
    NSView* view = queue.firstObject;
    [queue removeObjectAtIndex:0];
    if (pageClass && [view isKindOfClass:pageClass] && !view.hiddenOrHasHiddenAncestor) page = view;
    [queue addObjectsFromArray:view.subviews];
  }
  if (!page) {
    [@"no page" writeToFile:answer atomically:YES encoding:NSUTF8StringEncoding error:nil];
    return;
  }
  const double start = clock_gettime_nsec_np(CLOCK_UPTIME_RAW) / 1e9;
  __block double focused = 0, typedAt = 0;
  __block NSResponder<NSTextInputClient>* field = nil;
  [page keyDown:key(@":", 41, NSEventModifierFlagShift)];
  dispatch_source_t poll = dispatch_source_create(DISPATCH_SOURCE_TYPE_TIMER, 0, 0, dispatch_get_main_queue());
  dispatch_source_set_timer(poll, DISPATCH_TIME_NOW, NSEC_PER_MSEC / 2, 0);
  dispatch_source_set_event_handler(poll, ^{
    const double now = clock_gettime_nsec_np(CLOCK_UPTIME_RAW) / 1e9;
    if (!focused && (field = FocusedShellField(window))) {
      focused = now;
      [field keyDown:key(@"x", 7, 0)];
    } else if (focused && [FieldText(field) containsString:@"x"]) {
      typedAt = now;
    }
    if (typedAt || now - start > 5) {
      dispatch_source_cancel(poll);
      NSString* result = typedAt ? [NSString stringWithFormat:@"%.2f %.2f", (focused - start) * 1000, (typedAt - focused) * 1000]
                                 : [NSString stringWithFormat:@"%@ (%@)", focused ? @"no text" : @"no field", NSStringFromClass([window.firstResponder class])];
      [(field ?: window.firstResponder) keyDown:key([NSString stringWithFormat:@"%C", (unichar)27], 53, 0)];
      [result writeToFile:answer atomically:YES encoding:NSUTF8StringEncoding error:nil];
    }
  });
  dispatch_resume(poll);
}

// Measure on the main thread so the 50 ms file polling interval doesn't
// count towards switcher latency. Hold Control across successive samples.
static void MeasureTabLatency(NSWindow* window, NSString* title, NSString* answer, BOOL letter) {
  const uint64_t start = clock_gettime_nsec_np(CLOCK_UPTIME_RAW);
  SendShortcuts(window, @[letter ? @"t" : @"tab"]);
  const double handled = (clock_gettime_nsec_np(CLOCK_UPTIME_RAW) - start) / 1e6;
  dispatch_source_t poll = dispatch_source_create(DISPATCH_SOURCE_TYPE_TIMER, 0, 0, dispatch_get_main_queue());
  dispatch_source_set_timer(poll, DISPATCH_TIME_NOW, NSEC_PER_MSEC, 0);
  dispatch_source_set_event_handler(poll, ^{
    id card = AxFind(ShellRoot(window), title, 0);
    BOOL selected = [[card accessibilityValue] isEqual:@YES];
    double ms = (clock_gettime_nsec_np(CLOCK_UPTIME_RAW) - start) / 1e6;
    if (selected || ms > 5000) {
      dispatch_source_cancel(poll);
      NSString* result = selected ? [NSString stringWithFormat:@"%.2f", ms] : @"no highlight";
      if (letter && selected) result = [NSString stringWithFormat:@"%.3f %.2f", handled, ms];
      [result writeToFile:answer atomically:YES encoding:NSUTF8StringEncoding error:nil];
    }
  });
  dispatch_resume(poll);
}

// The first-run page runs in WebKit, outside Chromium DevTools. Exercise
// its controls without exposing a JavaScript evaluator to the test client.
static WKWebView* OnboardingView(NSView* root, NSURL* index) {
  if ([root isKindOfClass:WKWebView.class]) {
    WKWebView* web = (WKWebView*)root;
    return [web.URL.absoluteURL isEqual:index.absoluteURL] ? web : nil;
  }
  for (NSView* child in root.subviews) {
    WKWebView* web = OnboardingView(child, index);
    if (web) return web;
  }
  return nil;
}

static void DriveOnboarding(NSString* command, NSString* answer) {
  NSURL* index = [NSBundle.mainBundle.resourceURL URLByAppendingPathComponent:@"Onboarding/index.html"];
  for (NSWindow* window in NSApp.windows) {
    WKWebView* web = OnboardingView(window.contentView, index);
    if (!web) continue;
    NSString* script =
        @"const q = s => document.querySelector(s);"
         "if (command === 'state') {"
         "  if (q('.status')) return q('.status').textContent || 'review';"
         "  if (!q('.setup-link')) return document.body?.className || 'loading';"
         "  q('[data-do=sound][title=\"Mute sound\"]')?.click();"
         "  const video = q('video');"
         "  if (video.error) return video.error.message;"
         "  return video.duration > 0 ? 'film' : 'loading';"
         "}"
         "if (command === 'engine') {"
         "  const picker = q('select[data-name=engine]');"
         "  const next = [...picker.options].find(option => !option.selected);"
         "  if (picker.disabled || !next) return '';"
         "  picker.value = next.value;"
         "  picker.dispatchEvent(new Event('change', {bubbles:true}));"
         "  return next.text;"
         "}"
         "const buttons = {next:'[data-do=next]', sidebar:'[data-value=Sidebar]', dark:'[data-value=Dark]',"
         "  orange:'[data-value=Orange]', keycap:'[data-value=Keycap]', github:'[data-value=GitHub]',"
         "  block:'[data-name=block]', modal:'[data-name=modal]', restore:'[data-name=restore]',"
         "  finish:'[data-do=finish]', defaults:'[data-do=defaults]'};"
         "const button = q(buttons[command]);"
         "if (!button || button.disabled) return 'unavailable';"
         "button.click(); return 'ok';";
    [web callAsyncJavaScript:script arguments:@{@"command": command}
                     inFrame:nil inContentWorld:WKContentWorld.pageWorld
           completionHandler:^(id value, NSError* error) {
      NSString* result = error.localizedDescription ?: value ?: @"no response";
      [result writeToFile:answer atomically:YES encoding:NSUTF8StringEncoding error:nil];
    }];
    return;
  }
  [@"absent" writeToFile:answer atomically:YES encoding:NSUTF8StringEncoding error:nil];
}

// The window as the window server draws it, as a PNG at `path`.
static BOOL Photograph(NSWindow* window, NSString* path) {
  CGImageRef (*capture)(CGRect, uint32_t, uint32_t, uint32_t) = dlsym(RTLD_DEFAULT, "CGWindowListCreateImage");
  CGImageRef image = capture ? capture(CGRectNull, 1 << 3, (uint32_t)window.windowNumber, 1 << 0) : NULL;
  NSData* png = image ? [[[NSBitmapImageRep alloc] initWithCGImage:image] representationUsingType:NSBitmapImageFileTypePNG
                                                                                       properties:@{}] : nil;
  if (image) CFRelease(image);
  return [png writeToFile:path atomically:YES];
}

static void AxNames(id element, NSMutableArray<NSString*>* names, int depth) {
  if (depth > 60) return;
  for (id child in AxChildren(element)) {
    if (AxName(child)) [names addObject:AxName(child)];
    AxNames(child, names, depth + 1);
  }
}

static void WatchPointer(NSString* path) {
  InstallTestPointer();
  [NSTimer scheduledTimerWithTimeInterval:0.05 repeats:YES block:^(NSTimer* timer) {
    NSString* action = [NSString stringWithContentsOfFile:path encoding:NSUTF8StringEncoding error:nil];
    if (!action.length) return;
    // "field <verb> …" acts in the field that opens a compact window, and
    // "compact <verb> …" in such a window.
    BOOL field = [action hasPrefix:@"field "], compact = [action hasPrefix:@"compact "];
    if (field || compact) action = [action substringFromIndex:field ? 6 : 8];
    NSWindow* window = field ? FieldWindow() : compact ? CompactWindow() : ShellWindow();
    if (!window && !field && !compact) return;
    [NSFileManager.defaultManager removeItemAtPath:path error:nil];
    if (!window) {
      [@"none" writeToFile:[path stringByAppendingString:@".result"] atomically:YES encoding:NSUTF8StringEncoding error:nil];
      return;
    }
    NSView* root = ShellRoot(window);
    NSView* content = window.contentView;
    NSArray<NSString*>* words = [action componentsSeparatedByString:@" "];
    NSString* verb = words.firstObject;
    if (![verb isEqualToString:@"glass"]) root.hidden = NO;
    NSPoint (^at)(void) = ^{
      CGFloat x = words[1].doubleValue, y = words[2].doubleValue;
      return [content convertPoint:NSMakePoint(x, NSHeight(content.bounds) - y) toView:nil];
    };
    NSString* rest = words.count > 1 ? [action substringFromIndex:verb.length + 1] : @"";
    NSString* result = @"ok";
    BOOL gpui = IsGpuiRoot(root);
    if ([verb isEqualToString:@"windows"]) {
      // windows [FOLDER]: every window with an interface of Merlin's and the
      // names in it, for working out a test; with a picture of each in FOLDER.
      NSMutableArray<NSString*>* lines = [NSMutableArray array];
      for (NSWindow* each in NSApp.windows) {
        NSView* its = ShellRoot(each);
        if (!its) continue;
        if (rest.length) Photograph(each, [rest stringByAppendingFormat:@"/window-%lu.png", (unsigned long)lines.count]);
        NSMutableArray<NSString*>* names = [NSMutableArray array];
        AxNames(its, names, 0);
        [lines addObject:[NSString stringWithFormat:@"level %ld %@ %@: %@", (long)each.level,
                          !each.visible ? @"out" : each.occlusionState & NSWindowOcclusionStateVisible ? @"in sight" : @"covered",
                          NSStringFromRect(each.frame),
                          [names componentsJoinedByString:@" | "]]];
      }
      [[lines componentsJoinedByString:@"\n"] writeToFile:[path stringByAppendingString:@".result"] atomically:YES
                                                 encoding:NSUTF8StringEncoding error:nil];
      return;
    }
    if ([verb isEqualToString:@"onboarding"]) {
      DriveOnboarding(rest, [path stringByAppendingString:@".result"]);
      return;
    } else if (gpui && [verb isEqualToString:@"glass"]) {
      NSMutableArray<NSString*>* plates = [NSMutableArray array];
      CollectGlass(content, content, NO, [rest isEqualToString:@"blur"], plates);
      NSWorkspace* workspace = NSWorkspace.sharedWorkspace;
      BOOL reduced = workspace.accessibilityDisplayShouldReduceTransparency || workspace.accessibilityDisplayShouldIncreaseContrast;
      result = plates.count ? [plates componentsJoinedByString:@"\n"] : (reduced ? @"reduced" : @"none");
    } else if (gpui && [verb isEqualToString:@"probe"]) {
      // The empty strip and shell are the window's title bar, named for the
      // drag region React gave them.
      id hit = [root accessibilityHitTest:[window convertPointToScreen:at()]];
      result = [@"none:" stringByAppendingString:hit ? [hit accessibilityRole] ?: @"element" : @"nothing"];
      for (id element = hit; element; element = [element accessibilityParent]) {
        if ([[element accessibilityIdentifier] isEqual:@"MerlinWindowDragRegion"]) {
          result = @"drag";
          break;
        }
        if (!AxIsText(element) && AxName(element)) {
          result = [@"label:" stringByAppendingString:AxName(element)];
          break;
        }
        if (element == root) break;
      }
    } else if (gpui && [verb isEqualToString:@"find"]) {
      id element = AxFind(root, rest, 0);
      if (!element) {
        result = @"none";
      } else {
        NSRect frame = AxFrame(element, window);
        result = [NSString stringWithFormat:@"%g %g %g %g", NSMinX(frame), NSMinY(frame), NSWidth(frame), NSHeight(frame)];
      }
    } else if (gpui && [verb isEqualToString:@"scroll"] && words.count >= 4 && words.count <= 6) {
      // "scroll X Y DY [DX [PHASE]]": a trackpad's scroll of DY (and DX)
      // points at a place, as the window under the pointer gets it (a
      // negative DY scrolls down, a negative DX right). PHASE, began,
      // changed or ended, makes it one step of a two-finger gesture.
      NSPoint screen = [window convertPointToScreen:at()];
      CGFloat top = NSMaxY(NSScreen.screens.firstObject.frame);
      int32_t dx = words.count >= 5 ? (int32_t)words[4].intValue : 0;
      CGEventRef cg = CGEventCreateScrollWheelEvent(NULL, kCGScrollEventUnitPixel, 2, (int32_t)words[3].intValue, dx);
      if (words.count == 6) {
        NSDictionary<NSString*, NSNumber*>* phases =
            @{@"began": @(kCGScrollPhaseBegan), @"changed": @(kCGScrollPhaseChanged), @"ended": @(kCGScrollPhaseEnded)};
        CGEventSetIntegerValueField(cg, kCGScrollWheelEventIsContinuous, 1);
        CGEventSetIntegerValueField(cg, kCGScrollWheelEventScrollPhase, phases[words[5]].longLongValue);
        // Stamped now, as a trackpad's are, so a swipe's speed is its own.
        CGEventSetTimestamp(cg, clock_gettime_nsec_np(CLOCK_UPTIME_RAW));
      }
      CGEventSetLocation(cg, CGPointMake(screen.x, top - screen.y));
      CGEventSetIntegerValueField(cg, kCGMouseEventWindowUnderMousePointer, window.windowNumber);
      CGEventSetIntegerValueField(cg, kCGMouseEventWindowUnderMousePointerThatCanHandleThisEvent, window.windowNumber);
      NSEvent* event = [NSEvent eventWithCGEvent:cg];
      CFRelease(cg);
      MoveGpuiPointer(root, window, at());
      [root scrollWheel:event];
    } else if (gpui && [verb isEqualToString:@"selected"]) {
      id element = AxFind(root, rest, 0);
      NSArray* selected = [element accessibilitySelectedChildren];
      result = AxName(selected.firstObject) ?: @"none";
    } else if (gpui && [verb isEqualToString:@"state"]) {
      // A control's value as VoiceOver reads it: a switch's 0 or 1.
      id element = AxFind(root, rest, 0);
      id value = element ? [element accessibilityValue] : nil;
      result = element ? [NSString stringWithFormat:@"%@", value ?: @"nil"] : @"none";
    } else if (gpui && [verb isEqualToString:@"hover"]) {
      NSRange space = [rest rangeOfString:@" " options:NSBackwardsSearch];
      NSString* label = [rest substringToIndex:space.location];
      double ms = [rest substringFromIndex:space.location + 1].doubleValue;
      id element = AxFind(root, label, 0);
      if (!element) {
        result = @"none";
      } else {
        NSRect screen = [element accessibilityFrame];
        NSPoint middle = NSMakePoint(NSMidX(screen), NSMidY(screen));
        MoveTestPointer(middle, window.windowNumber);
        MoveGpuiPointer(root, window, [window convertPointFromScreen:middle]);
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(ms * NSEC_PER_MSEC)), dispatch_get_main_queue(), ^{
          MoveTestPointer(NSMakePoint(-100000, -100000), 0);
          MoveGpuiPointer(root, window, NSMakePoint(-100000, -100000));
        });
      }
    } else if (gpui && [verb isEqualToString:@"move"]) {
      // The pointer brought to a point and left there, as a hand rests it
      // (at the window's edge, say); "move -1 -1" takes it out of the window.
      NSPoint point = at();
      BOOL away = words[1].doubleValue < 0 && words[2].doubleValue < 0;
      MoveTestPointer(away ? NSMakePoint(-100000, -100000) : [window convertPointToScreen:point], away ? 0 : window.windowNumber);
      MoveGpuiPointer(root, window, away ? NSMakePoint(-100000, -100000) : point);
    } else if (gpui && [verb isEqualToString:@"leave"]) {
      NSPoint point = at();
      MoveTestPointer([window convertPointToScreen:point], 0);
      [root mouseExited:[NSEvent enterExitEventWithType:NSEventTypeMouseExited location:point modifierFlags:0
                                              timestamp:NSProcessInfo.processInfo.systemUptime
                                           windowNumber:window.windowNumber context:nil
                                            eventNumber:0 trackingNumber:0 userData:NULL]];
    } else if (gpui && [verb isEqualToString:@"rightclick"]) {
      NSPoint point = at();
      MoveGpuiPointer(root, window, point);
      [root rightMouseDown:PointerEvent(NSEventTypeRightMouseDown, window, point)];
      [root rightMouseUp:PointerEvent(NSEventTypeRightMouseUp, window, point)];
    } else if (gpui && [verb isEqualToString:@"click"]) {
      // A press GPUI's view gets as a background window's first click would.
      // The pointer gets there first, as a hand's would: GPUI presses what
      // the pointer is over.
      NSPoint point = at();
      MoveGpuiPointer(root, window, point);
      [root mouseDown:PointerEvent(NSEventTypeLeftMouseDown, window, point)];
      [root mouseUp:PointerEvent(NSEventTypeLeftMouseUp, window, point)];
    } else if (gpui && ([verb isEqualToString:@"drag"] || [verb isEqualToString:@"dragwait"])
               && (words.count == 5 || words.count == 6)) {
      // A press at one point carried to another over a fifth of a second, as
      // a hand drags, then held there for the milliseconds given, if any:
      // the moves come a frame apart. A second drag needs to wait until
      // the first one ends even if the slider has already reached its limit.
      BOOL waitForRelease = [verb isEqualToString:@"dragwait"];
      NSPoint from = at();
      CGFloat x = words[3].doubleValue, y = words[4].doubleValue;
      NSPoint to = [content convertPoint:NSMakePoint(x, NSHeight(content.bounds) - y) toView:nil];
      MoveGpuiPointer(root, window, from);
      [root mouseDown:PointerEvent(NSEventTypeLeftMouseDown, window, from)];
      const int steps = 12;
      const double hold = words.count == 6 ? words[5].doubleValue : 0;
      for (int step = 1; step <= steps; step++) {
        NSPoint point = NSMakePoint(from.x + (to.x - from.x) * step / steps, from.y + (to.y - from.y) * step / steps);
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(step * 16 * NSEC_PER_MSEC)), dispatch_get_main_queue(), ^{
          [root mouseDragged:PointerEvent(NSEventTypeLeftMouseDragged, window, point)];
          if (step < steps) return;
          dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(hold * NSEC_PER_MSEC)), dispatch_get_main_queue(), ^{
            [root mouseUp:PointerEvent(NSEventTypeLeftMouseUp, window, point)];
            if (waitForRelease) {
              [@"ok" writeToFile:[path stringByAppendingString:@".result"] atomically:YES encoding:NSUTF8StringEncoding error:nil];
            }
          });
        });
      }
      if (waitForRelease) return;
    } else if (gpui && [verb isEqualToString:@"droplink"] && words.count >= 5) {
      // A link dragged in from another app over one point, then let go there
      // after the milliseconds given; without a point to let go it leaves.
      TestDrag* drag = [TestDrag new];
      drag.draggingPasteboard = [NSPasteboard pasteboardWithUniqueName];
      drag.draggingDestinationWindow = window;
      [drag.draggingPasteboard clearContents];
      [drag.draggingPasteboard writeObjects:@[[NSURL URLWithString:words[4]]]];
      drag.draggingLocation = at();
      id<NSDraggingDestination> view = (id<NSDraggingDestination>)root;
      [view draggingEntered:(id<NSDraggingInfo>)drag];
      [view draggingUpdated:(id<NSDraggingInfo>)drag];
      BOOL leaves = words.count > 5 && [words[5] isEqualToString:@"leave"];
      dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(words[3].doubleValue * NSEC_PER_MSEC)), dispatch_get_main_queue(), ^{
        if (leaves) {
          [view draggingExited:(id<NSDraggingInfo>)drag];
        } else {
          [view performDragOperation:(id<NSDraggingInfo>)drag];
          [view concludeDragOperation:(id<NSDraggingInfo>)drag];
        }
      });
    } else if (gpui && [verb isEqualToString:@"pageclick"] && words.count >= 3) {
      // Through the window, as a hand's: GPUI passes it on to the page there.
      NSPoint point = at();
      NSEventModifierFlags held = words.count > 3 && [words[3] isEqualToString:@"shift"] ? NSEventModifierFlagShift : 0;
      for (NSNumber* kind in @[@(NSEventTypeMouseMoved), @(NSEventTypeLeftMouseDown), @(NSEventTypeLeftMouseUp)]) {
        NSEvent* event = PointerEvent(kind.unsignedIntegerValue, window, point);
        [window sendEvent:[NSEvent mouseEventWithType:event.type location:point modifierFlags:held
                                            timestamp:event.timestamp windowNumber:window.windowNumber context:nil
                                          eventNumber:0 clickCount:event.clickCount pressure:event.pressure]];
      }
    } else if (gpui && [verb isEqualToString:@"pagelink"] && words.count >= 3) {
      // As the page's own script tells it. WebKit gives a page the pointer
      // only in a key window, which a test's never is.
      NSPoint point = at();
      NSView* frame = window.contentView.superview;
      NSView* page = [frame hitTest:[frame convertPoint:point fromView:nil]];
      if ([page isKindOfClass:WKWebView.class]) {
        [(WKWebView*)page callAsyncJavaScript:@"window.webkit.messageHandlers.linkHover.postMessage(address)"
                                    arguments:@{@"address": words.count > 3 ? words[3] : @""}
                                      inFrame:nil
                               inContentWorld:[WKContentWorld worldWithName:@"MerlinEditorFocus"]
                            completionHandler:nil];
      } else {
        result = @"none";
      }
    } else if ([verb isEqualToString:@"front"]) {
      // From here on the instance takes itself for the app in front, with its
      // window key and in sight, which it never is: motion plays only there.
      IMP yes = imp_implementationWithBlock(^BOOL(id self) { return YES; });
      IMP no = imp_implementationWithBlock(^BOOL(id self) { return NO; });
      IMP visible = imp_implementationWithBlock(^NSUInteger(id self) { return NSWindowOcclusionStateVisible; });
      method_setImplementation(class_getInstanceMethod(NSApplication.class, @selector(isActive)), yes);
      method_setImplementation(class_getInstanceMethod(NSWindow.class, @selector(isKeyWindow)), yes);
      method_setImplementation(class_getInstanceMethod(NSWindow.class, @selector(occlusionState)), visible);
      method_setImplementation(class_getInstanceMethod(NSProcessInfo.class, @selector(isLowPowerModeEnabled)), no);
      [NSNotificationCenter.defaultCenter postNotificationName:NSWindowDidChangeOcclusionStateNotification object:window];
      [NSNotificationCenter.defaultCenter postNotificationName:NSWindowDidBecomeKeyNotification object:window];
    } else if ([verb isEqualToString:@"away"]) {
      // After `front`: another app, or a panel over this one, takes the keyboard.
      IMP no = imp_implementationWithBlock(^BOOL(id self) { return NO; });
      method_setImplementation(class_getInstanceMethod(NSWindow.class, @selector(isKeyWindow)), no);
      [NSNotificationCenter.defaultCenter postNotificationName:NSWindowDidResignKeyNotification object:window];
    } else if ([verb isEqualToString:@"clipboard"]) {
      result = [TestClipboard() stringForType:NSPasteboardTypeString] ?: @"none";
    } else if ([verb isEqualToString:@"windowdrags"]) {
      result = [NSString stringWithFormat:@"%ld", (long)WindowDrags];
    } else if (gpui && [verb isEqualToString:@"type"]) {
      // A background window gets no keys from the window server: its view
      // is handed them, a character at a time, as a keyboard would send them.
      for (NSUInteger i = 0; i < rest.length; i++) {
        NSString* character = [rest substringWithRange:NSMakeRange(i, 1)];
        [root keyDown:KeyEvent(window, character, 0, 0, NO)];
      }
    } else if (gpui && [verb isEqualToString:@"shortcut"]) {
      result = SendShortcuts(window, [rest componentsSeparatedByString:@" "]);
    } else if (gpui && [verb isEqualToString:@"press"] && words.count == 3) {
      // A whole key press by its code, "press ctrl-alt 90", by the way a real
      // one comes: what listens before any window does hears it too.
      NSDictionary<NSString*, NSNumber*>* flags = @{
        @"ctrl": @(NSEventModifierFlagControl), @"alt": @(NSEventModifierFlagOption),
        @"shift": @(NSEventModifierFlagShift), @"cmd": @(NSEventModifierFlagCommand),
      };
      NSEventModifierFlags held = 0;
      for (NSString* name in [words[1] componentsSeparatedByString:@"-"]) held |= flags[name].unsignedIntegerValue;
      const unsigned short code = (unsigned short)words[2].intValue;
      NSString* typed = @{@36: @"\r", @53: [NSString stringWithFormat:@"%C", (unichar)27]}[@(code)] ?: @" ";
      void (^send)(NSEventType, NSEventModifierFlags, NSString*, unsigned short) =
          ^(NSEventType type, NSEventModifierFlags with, NSString* letters, unsigned short key) {
            [NSApp sendEvent:[NSEvent keyEventWithType:type location:NSZeroPoint modifierFlags:with
                                             timestamp:NSProcessInfo.processInfo.systemUptime windowNumber:window.windowNumber
                                               context:nil characters:letters charactersIgnoringModifiers:letters isARepeat:NO
                                               keyCode:key]];
          };
      send(NSEventTypeFlagsChanged, held, @"", 59);
      send(NSEventTypeKeyDown, held, typed, code);
      send(NSEventTypeKeyUp, held, typed, code);
      send(NSEventTypeFlagsChanged, 0, @"", 59);
    } else if (gpui && [verb isEqualToString:@"hold"] && words.count == 3) {
      NSEvent* down = KeyEvent(window, words[1], 0, NSEventModifierFlagCommand, NO);
      if (![window performKeyEquivalent:down]) [NSApp.mainMenu performKeyEquivalent:down];
      dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(words[2].doubleValue * NSEC_PER_MSEC)), dispatch_get_main_queue(), ^{
        // Chromium hands this one on to the key window, which the instance never has.
        Method key = class_getInstanceMethod(NSApplication.class, @selector(keyWindow));
        IMP none = method_setImplementation(key, imp_implementationWithBlock(^NSWindow*(id self) { return window; }));
        [NSApp sendEvent:[NSEvent keyEventWithType:NSEventTypeKeyUp location:NSZeroPoint modifierFlags:NSEventModifierFlagCommand
                                         timestamp:NSProcessInfo.processInfo.systemUptime windowNumber:window.windowNumber
                                           context:nil characters:words[1] charactersIgnoringModifiers:words[1] isARepeat:NO
                                           keyCode:0]];
        method_setImplementation(key, none);
      });
    } else if (gpui && ([verb isEqualToString:@"tab-latency"] || [verb isEqualToString:@"t-latency"])) {
      MeasureTabLatency(window, rest, [path stringByAppendingString:@".result"], [verb isEqualToString:@"t-latency"]);
      result = nil;
    } else if ([verb isEqualToString:@"front"]) {
      SetPagesInFront([rest isEqualToString:@"on"]);
      result = @"ok";
    } else if ([verb isEqualToString:@"responder"]) {
      result = NSStringFromClass(window.firstResponder.class) ?: @"none";
    } else if (gpui && [verb isEqualToString:@"key"]) {
      BOOL command = [rest hasPrefix:@"cmd-"];
      NSString* name = command ? [rest substringFromIndex:4] : rest;
      NSDictionary<NSString*, NSArray*>* keys = @{
        @"up": @[[NSString stringWithFormat:@"%C", (unichar)NSUpArrowFunctionKey], @126],
        @"down": @[[NSString stringWithFormat:@"%C", (unichar)NSDownArrowFunctionKey], @125],
        @"tab": @[@"\t", @48],
        @"return": @[@"\r", @36],
        @"escape": @[[NSString stringWithFormat:@"%C", (unichar)27], @53],
        @"backspace": @[[NSString stringWithFormat:@"%C", (unichar)127], @51],
      };
      NSArray* key = keys[name];
      if (!key && command && name.length == 1) {
        // A ⌘ letter is a menu's key equivalent, as AppKit would send it
        // to the main menu before the window.
        NSEvent* event = KeyEvent(window, name, 0, NSEventModifierFlagCommand, NO);
        if (![NSApp.mainMenu performKeyEquivalent:event] && ![root performKeyEquivalent:event]) [root keyDown:event];
      } else if (!key) {
        result = @"unknown key";
      } else {
        NSEvent* event = KeyEvent(window, key[0], [key[1] unsignedShortValue], command ? NSEventModifierFlagCommand : 0, NO);
        // ⌘ keys reach a view as key equivalents first, as AppKit sends them.
        if (!command || ![root performKeyEquivalent:event]) [root keyDown:event];
      }
    } else if (gpui && ([verb isEqualToString:@"increment"] || [verb isEqualToString:@"decrement"])) {
      // VoiceOver's increment or decrement on the control with that label.
      id element = AxFind(root, rest, 0);
      if (!element) {
        result = @"none";
      } else if ([verb isEqualToString:@"increment"]) {
        [element accessibilityPerformIncrement];
      } else {
        [element accessibilityPerformDecrement];
      }
    } else if (gpui && [verb isEqualToString:@"unlabelled"]) {
      NSMutableArray<NSString*>* found = [NSMutableArray array];
      AxUnlabelled(root, window, found, 0);
      result = found.count ? [found componentsJoinedByString:@"\n"] : @"none";
    } else if (gpui && [verb isEqualToString:@"names"]) {
      NSMutableArray<NSString*>* names = [NSMutableArray array];
      AxNames(root, names, 0);
      result = [names componentsJoinedByString:@"\n"];
    } else if (gpui && [verb isEqualToString:@"texts"]) {
      NSMutableArray<NSString*>* texts = [NSMutableArray array];
      AxTexts(root, texts, 0);
      result = [texts componentsJoinedByString:@"\n"];
    } else if ([verb isEqualToString:@"probe"]) {
      NSView* hit = [content.superview hitTest:at()];
      result = [@"none:" stringByAppendingString:hit ? NSStringFromClass(hit.class) : @"nothing"];
      if ([NSStringFromClass(hit.class) hasSuffix:@"MerlinWindowDragRegion"]) {
        result = @"drag";
      } else {
        for (NSView* view = hit; view; view = view.superview) {
          if (view.isAccessibilityElement && view.accessibilityLabel.length &&
              ![NSStringFromClass(view.class) isEqualToString:@"RCTTextView"]) {
            result = [@"label:" stringByAppendingString:view.accessibilityLabel];
            break;
          }
        }
      }
    } else if ([verb isEqualToString:@"click"]) {
      NSPoint point = at();
      for (int i = 0; i < 2; ++i) {
        NSEventType kind = i == 0 ? NSEventTypeLeftMouseDown : NSEventTypeLeftMouseUp;
        [NSApp postEvent:[NSEvent mouseEventWithType:kind location:point modifierFlags:0
                                           timestamp:NSProcessInfo.processInfo.systemUptime
                                        windowNumber:window.windowNumber context:nil eventNumber:0
                                          clickCount:1 pressure:kind == NSEventTypeLeftMouseDown ? 1 : 0]
                 atStart:NO];
      }
    } else if ([verb isEqualToString:@"find"]) {
      NSView* view = FindTestView(root, rest);
      if (!view) {
        result = @"none";
      } else {
        NSRect frame = [view convertRect:view.bounds toView:content];
        result = [NSString stringWithFormat:@"%g %g %g %g", NSMinX(frame), NSHeight(content.bounds) - NSMaxY(frame),
                                            NSWidth(frame), NSHeight(frame)];
      }
    } else if ([verb isEqualToString:@"hover"]) {
      NSRange space = [rest rangeOfString:@" " options:NSBackwardsSearch];
      NSString* label = [rest substringToIndex:space.location];
      double ms = [rest substringFromIndex:space.location + 1].doubleValue;
      NSView* view = FindTestView(root, label);
      if (!view) {
        result = @"none";
      } else {
        NSPoint middle = [view convertPoint:NSMakePoint(NSMidX(view.bounds), NSMidY(view.bounds)) toView:nil];
        MoveTestPointer([window convertPointToScreen:middle], window.windowNumber);
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(ms * NSEC_PER_MSEC)), dispatch_get_main_queue(), ^{
          MoveTestPointer(NSMakePoint(-100000, -100000), 0);
        });
      }
    } else if ([verb isEqualToString:@"snap"]) {
      // snap H PATH: the window's top H points as a PNG at PATH, drawn by the views themselves.
      NSRange space = [rest rangeOfString:@" "];
      CGFloat height = [rest substringToIndex:space.location].doubleValue;
      NSString* out = [rest substringFromIndex:space.location + 1];
      NSRect rect = NSMakeRect(0, NSHeight(content.bounds) - height, NSWidth(content.bounds), height);
      NSBitmapImageRep* bitmap = [content bitmapImageRepForCachingDisplayInRect:rect];
      [content cacheDisplayInRect:rect toBitmapImageRep:bitmap];
      [[bitmap representationUsingType:NSBitmapImageFileTypePNG properties:@{}] writeToFile:out atomically:YES];
    } else if ([verb isEqualToString:@"shot"]) {
      // shot PATH: the window as the window server draws it, page and all.
      result = Photograph(window, rest) ? @"ok" : @"none";
    } else if ([verb isEqualToString:@"menu"]) {
      result = ShownMenu.count ? [ShownMenu componentsJoinedByString:@"\n"] : @"none";
      ShownMenu = nil;
    } else if ([verb isEqualToString:@"pick"]) {
      MenuPick = rest;
    } else if ([verb isEqualToString:@"dragged"]) {
      result = DraggedFiles.count ? [DraggedFiles componentsJoinedByString:@"\n"] : @"none";
      DraggedFiles = nil;
    } else if ([verb isEqualToString:@"texts"]) {
      NSMutableArray<NSString*>* texts = [NSMutableArray array];
      CollectTexts(root, texts);
      result = [texts componentsJoinedByString:@"\n"];
    } else if ([verb isEqualToString:@"shell-field"]) {
      result = FocusedShellField(window) ? @"focused" : @"none";
    } else if ([verb isEqualToString:@"latency"]) {
      MeasureKeyLatency(window, [path stringByAppendingString:@".result"]);
      result = nil;  // answered once the field shows the key
    } else {
      result = @"unknown";
    }
    if (result) [result writeToFile:[path stringByAppendingString:@".result"] atomically:YES encoding:NSUTF8StringEncoding error:nil];
  }];
}

// Simulate only the macOS decision. Chromium still handles the real site
// request, and the test chooses when macOS answers through its profile file.
static void MockLocationPermission(NSString *responseFile) {
  // Keep the delegate in the fixture so Core Location cannot send the host
  // Mac's actual authorization state or ask the person running the test.
  static char delegateKey;
  Class manager = CLLocationManager.class;
  method_setImplementation(class_getInstanceMethod(manager, @selector(setDelegate:)),
      imp_implementationWithBlock(^(CLLocationManager *sender, id delegate) {
        objc_setAssociatedObject(sender, &delegateKey, delegate, OBJC_ASSOCIATION_RETAIN_NONATOMIC);
      }));
  method_setImplementation(class_getInstanceMethod(manager, @selector(startUpdatingLocation)),
      imp_implementationWithBlock(^(CLLocationManager *sender) {}));
  method_setImplementation(class_getInstanceMethod(manager, @selector(requestWhenInUseAuthorization)),
      imp_implementationWithBlock(^(CLLocationManager *sender) {
        [NSTimer scheduledTimerWithTimeInterval:0.05 repeats:YES block:^(NSTimer *timer) {
          NSString *response = [NSString stringWithContentsOfFile:responseFile
                                                        encoding:NSUTF8StringEncoding error:nil];
          if (!response) return;
          [timer invalidate];
          id<CLLocationManagerDelegate> delegate = objc_getAssociatedObject(sender, &delegateKey);
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
          [delegate locationManager:sender didChangeAuthorizationStatus:
              [response isEqualToString:@"allow"] ? kCLAuthorizationStatusAuthorizedAlways : kCLAuthorizationStatusDenied];
#pragma clang diagnostic pop
        }];
      }));
}

// A panel can take the keyboard without its app coming forward, as the field
// for a compact window does over any app. In a test it is never seen and never
// has the keyboard, which belongs to whoever is using the Mac.
static BOOL FloatsOverApps(NSWindow* window) {
  if ((window.styleMask & NSWindowStyleMaskNonactivatingPanel) == 0) return NO;
  // Behind the desktop's picture, where it is still drawn.
  window.level = CGWindowLevelForKey(kCGDesktopWindowLevelKey) - 1;
  window.ignoresMouseEvents = YES;
  return YES;
}

static void KeepPanelsAside(void) {
  Method order = class_getInstanceMethod(NSWindow.class, @selector(makeKeyAndOrderFront:));
  void (*originalOrder)(id, SEL, id) = (void (*)(id, SEL, id))method_getImplementation(order);
  method_setImplementation(order, imp_implementationWithBlock(^(NSWindow* window, id sender) {
    if (FloatsOverApps(window)) [window orderFrontRegardless];
    else originalOrder(window, @selector(makeKeyAndOrderFront:), sender);
  }));
  Method key = class_getInstanceMethod(NSWindow.class, @selector(makeKeyWindow));
  void (*originalKey)(id, SEL) = (void (*)(id, SEL))method_getImplementation(key);
  method_setImplementation(key, imp_implementationWithBlock(^(NSWindow* window) {
    if (!FloatsOverApps(window)) originalKey(window, @selector(makeKeyWindow));
  }));
}

// The shell draws by the display's ticks. Asleep, as it soon is behind a locked
// screen, a display has none, and nothing a test waits for would ever appear:
// the shell's windows are asked for their frames instead.
static void DrawWithoutADisplay(void) {
  [NSTimer scheduledTimerWithTimeInterval:1.0 / 60 repeats:YES block:^(NSTimer* timer) {
    if (!CGDisplayIsAsleep(CGMainDisplayID())) return;
    for (NSWindow* window in NSApp.windows) {
      NSView* root = window.visible ? ShellRoot(window) : nil;
      if (root && IsGpuiRoot(root)) [(id<CALayerDelegate>)root displayLayer:root.layer];
    }
  }];
}

__attribute__((constructor)) static void MerlinTestInBackground(void) {
  // Helpers (renderers, GPU, utilities) never see this library: the browser
  // removes the variable before it launches any of them.
  unsetenv("DYLD_INSERT_LIBRARIES");
  char** argv = *_NSGetArgv();
  for (int i = 1; i < *_NSGetArgc(); ++i) {
    if (strncmp(argv[i], "--type=", 7) == 0) return;
  }
  KeepPanelsAside();
  // Before anything else can ask for it: GPUI and Chromium keep what they get.
  method_setImplementation(class_getClassMethod(NSPasteboard.class, @selector(generalPasteboard)),
      imp_implementationWithBlock(^NSPasteboard*(id self) { return TestClipboard(); }));
  if ([NSProcessInfo.processInfo.arguments containsObject:@"--merlin-e2e-location"]) {
    for (NSString *arg in NSProcessInfo.processInfo.arguments) {
      if ([arg hasPrefix:@"--user-data-dir="]) {
        NSString *profile = [arg substringFromIndex:[@"--user-data-dir=" length]];
        MockLocationPermission([profile stringByAppendingPathComponent:@"location-response"]);
        break;
      }
    }
  }
  ProcessSerialNumber psn = {0, kCurrentProcess};
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
  TransformProcessType(&psn, kProcessTransformToBackgroundApplication);
#pragma clang diagnostic pop
  [NSNotificationCenter.defaultCenter
      addObserverForName:NSApplicationWillFinishLaunchingNotification
                  object:nil
                   queue:nil
              usingBlock:^(NSNotification* note) {
                [NSApp setActivationPolicy:NSApplicationActivationPolicyProhibited];
                DrawWithoutADisplay();
                NSString* sight = NSProcessInfo.processInfo.environment[@"MERLIN_E2E_PIP_SIGHT"];
                if (sight) WatchPictureInPictureWindow(sight);
                if ([NSProcessInfo.processInfo.environment[@"MERLIN_E2E_ANSWER_VISIBLE_PROMPT"] isEqual:@"1"])
                  AnswerVisiblePrompt();
                NSString* pointer = NSProcessInfo.processInfo.environment[@"MERLIN_E2E_POINTER"];
                if (pointer) WatchPointer(pointer);
                NSString* prompt_log =
                    NSProcessInfo.processInfo.environment[@"MERLIN_E2E_EXTERNAL_PROMPT_LOG"];
                if (prompt_log) {
                  [NSTimer scheduledTimerWithTimeInterval:0.1
                                                   repeats:YES
                                                     block:^(NSTimer* timer) {
                    for (NSWindow* window in NSApp.windows) {
                      if ([window.title hasPrefix:@"Open "] && [window.title hasSuffix:@"?"]) {
                        [window.title writeToFile:prompt_log
                                       atomically:YES
                                         encoding:NSUTF8StringEncoding
                                            error:nil];
                        [timer invalidate];
                        break;
                      }
                    }
                  }];
                }
              }];
}
