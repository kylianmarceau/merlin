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

// The GPUI shell's setup journey; nil while the window doesn't show it.
static NSString* GpuiSetupScroll(NSWindow* window, NSString* action);

static void WatchSetupScroll(NSString* path) {
  [NSTimer scheduledTimerWithTimeInterval:0.06 repeats:YES block:^(NSTimer* timer) {
    NSString* action = [NSString stringWithContentsOfFile:path encoding:NSUTF8StringEncoding error:nil];
    if (!action.length) return;
    for (NSWindow* window in NSApp.windows) {
      NSString* gpui = GpuiSetupScroll(window, action);
      if (gpui) {
        [gpui writeToFile:[path stringByAppendingString:@".result"] atomically:YES encoding:NSUTF8StringEncoding error:nil];
        [NSFileManager.defaultManager removeItemAtPath:path error:nil];
        return;
      }
      NSView* canvas = FindTestView(window.contentView, @".FlightCanvas");
      NSScrollView* document = canvas.enclosingScrollView;
      if (!document || NSHeight(document.documentVisibleRect) < 1) continue;
      NSString* result = @"ok";
      if ([action isEqualToString:@"position"]) {
        result = [NSString stringWithFormat:@"%.4f", NSMinY(document.documentVisibleRect) / NSHeight(document.documentVisibleRect)];
      } else if ([action isEqualToString:@"camera"]) {
        NSView* journey = FindTestView(window.contentView, @".MerlinSnowJourney");
        if (![journey respondsToSelector:NSSelectorFromString(@"travelStation")]) continue;
        result = [[journey valueForKey:@"travelStation"] stringValue];
      } else if ([action hasPrefix:@"wheel "]) {
        int distance = [[action substringFromIndex:6] intValue];
        CGEventRef wheel = CGEventCreateScrollWheelEvent(NULL, kCGScrollEventUnitPixel, 1, distance);
        [canvas scrollWheel:[NSEvent eventWithCGEvent:wheel]];
        CFRelease(wheel);
      } else if ([action isEqualToString:@"escape"]) {
        NSString* escape = [NSString stringWithFormat:@"%C", (unichar)27];
        [NSApp postEvent:[NSEvent keyEventWithType:NSEventTypeKeyDown location:NSZeroPoint modifierFlags:0
            timestamp:NSProcessInfo.processInfo.systemUptime windowNumber:window.windowNumber context:nil
            characters:escape charactersIgnoringModifiers:escape isARepeat:NO keyCode:53] atStart:YES];
      } else if ([action hasPrefix:@"press "]) {
        NSView* control = FindTestView(document, [action substringFromIndex:6]);
        if (!control || ![control accessibilityPerformPress]) continue;
      } else { return; }
      [result writeToFile:[path stringByAppendingString:@".result"] atomically:YES encoding:NSUTF8StringEncoding error:nil];
      [NSFileManager.defaultManager removeItemAtPath:path error:nil];
      return;
    }
  }];
}

// Hit-test the sculpture in the isolated first-run window without ordering
// the window on screen. Chromium hides its React root when launched with -j.
static void WatchOpeningDrag(NSString* path) {
  __block __weak NSView* held = nil;
  [NSTimer scheduledTimerWithTimeInterval:0.08 repeats:YES block:^(NSTimer* timer) {
    NSString* action = [NSString stringWithContentsOfFile:path encoding:NSUTF8StringEncoding error:nil];
    BOOL press = [action isEqualToString:@"press"];
    if (!press && ![action isEqualToString:@"release"]) return;
    for (NSWindow* window in NSApp.windows) {
      NSView* content = window.contentView;
      NSPoint point = [content convertPoint:NSMakePoint(NSMidX(content.bounds), NSMidY(content.bounds)) toView:nil];
      NSView* target = held;
      if (press) {
        BOOL react = NO;
        for (NSView* shell in content.subviews) {
          if (![NSStringFromClass(shell.class) isEqualToString:@"RCTRootView"]) continue;
          react = YES;
          BOOL wasHidden = shell.hidden;
          shell.hidden = NO;
          target = [content.superview hitTest:point];
          shell.hidden = wasHidden;
          break;
        }
        // The GPUI shell hosts the film's view under its own drawing, which
        // lets presses through to it.
        if (!react) {
          NSView* film = FindTestView(content, @".FlightCanvas");
          // Chromium hides the shell's root view in a window launched with -j.
          if (film && film.window == window) {
            target = film;
            point = [film convertPoint:NSMakePoint(NSMidX(film.bounds), NSMidY(film.bounds)) toView:nil];
          }
        }
      }
      if (target.window != window || ![NSStringFromClass(target.class) hasSuffix:@".FlightCanvas"]) continue;
      NSEvent* (^event)(NSEventType, NSPoint) = ^(NSEventType kind, NSPoint location) {
        return [NSEvent mouseEventWithType:kind location:location modifierFlags:0
            timestamp:NSProcessInfo.processInfo.systemUptime windowNumber:window.windowNumber
            context:nil eventNumber:0 clickCount:1 pressure:1];
      };
      if (press) {
        held = target;
        [target mouseDown:event(NSEventTypeLeftMouseDown, point)];
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 80*NSEC_PER_MSEC), dispatch_get_main_queue(), ^{
          [target mouseDragged:event(NSEventTypeLeftMouseDragged, NSMakePoint(point.x+90, point.y+35))];
        });
      } else {
        [held mouseUp:event(NSEventTypeLeftMouseUp, point)];
        [timer invalidate];
      }
      [NSFileManager.defaultManager removeItemAtPath:path error:nil];
      return;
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
//   find LABEL     "X Y W H" of the control with that accessible label
//   selected LABEL (GPUI) the selected child's accessible label, or none
//   hover LABEL MS the pointer rests on that control's middle for MS ms, then
//                  leaves the window
//   move X Y       (GPUI) the pointer rests at that point; at -1 -1 it leaves
//   scroll X Y DY [DX [PHASE]] (GPUI) a trackpad's scroll there; negative DY
//                  is down, negative DX is right; PHASE (began, changed,
//                  ended) makes it a step of a two-finger gesture
//   drag X1 Y1 X2 Y2 [MS] (GPUI) a press carried from one point to another,
//                  held there MS ms before it lets go
//   type TEXT      (GPUI) TEXT typed, a key at a time, into what has focus
//   key NAME       (GPUI) one key: up, down, tab, return, escape or backspace,
//                  "cmd-" before it for ⌘
//   shortcut KEYS  (GPUI) one or more strokes through the host NSWindow,
//                  e.g. "ctrl-down tab shift-tab ctrl-up". "tab-down" and
//                  "tab-up" leave time to inspect a held Tab.
//   tab-latency TITLE  time from pressing Tab to TITLE being highlighted
//   responder      the class with keyboard focus in the host window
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

static void InstallTestPointer(void) {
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

// A mouse event at `inWindow`, as the window server would send it.
static NSEvent* PointerEvent(NSEventType kind, NSWindow* window, NSPoint inWindow) {
  BOOL down = kind == NSEventTypeLeftMouseDown || kind == NSEventTypeLeftMouseDragged;
  return [NSEvent mouseEventWithType:kind location:inWindow modifierFlags:0
                           timestamp:NSProcessInfo.processInfo.systemUptime windowNumber:window.windowNumber
                             context:nil eventNumber:0 clickCount:kind == NSEventTypeMouseMoved ? 0 : 1
                            pressure:down ? 1 : 0];
}

// A key press for the view, as the window server would send it.
static NSEvent* KeyEvent(NSWindow* window, NSString* characters, unsigned short code, NSEventModifierFlags flags) {
  return [NSEvent keyEventWithType:NSEventTypeKeyDown location:NSZeroPoint modifierFlags:flags
                         timestamp:NSProcessInfo.processInfo.systemUptime windowNumber:window.windowNumber
                           context:nil characters:characters charactersIgnoringModifiers:characters
                         isARepeat:NO keyCode:code];
}

// Unlike "key", exercise the window's real shortcut routing, even while the
// test app is hidden and has no key window. Never activate or refocus it.
// A sequence in one command runs without a frame between keystrokes.
static NSString* SendShortcuts(NSWindow* window, NSArray<NSString*>* strokes) {
  static NSEventModifierFlags held = 0;
  for (NSString* stroke in strokes) {
    if ([stroke isEqual:@"ctrl-down"] || [stroke isEqual:@"ctrl-up"]) {
      held = [stroke isEqual:@"ctrl-down"] ? NSEventModifierFlagControl : 0;
      [window sendEvent:[NSEvent keyEventWithType:NSEventTypeFlagsChanged location:NSZeroPoint modifierFlags:held
                                         timestamp:NSProcessInfo.processInfo.systemUptime windowNumber:window.windowNumber
                                           context:nil characters:@"" charactersIgnoringModifiers:@"" isARepeat:NO keyCode:59]];
      continue;
    }
    NSDictionary<NSString*, NSArray*>* keys = @{
      @"cmd-s": @[@"s", @1, @(NSEventModifierFlagCommand)],
      @"cmd-t": @[@"t", @17, @(NSEventModifierFlagCommand)],
      @"cmd-k": @[@"k", @40, @(NSEventModifierFlagCommand)],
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
    NSArray* key = keys[downOnly || upOnly ? @"tab" : stroke];
    if (!key) return [@"unknown shortcut " stringByAppendingString:stroke];
    NSEventModifierFlags flags = held | [key[2] unsignedIntegerValue];
    unsigned short code = [key[1] unsignedShortValue];
    if (!upOnly) {
      NSEvent* event = KeyEvent(window, key[0], code, flags);
      if (!flags || ![window performKeyEquivalent:event]) [window sendEvent:event];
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

static NSString* GpuiSetupScroll(NSWindow* window, NSString* action) {
  NSView* root = FindTestView(window.contentView, @"GPUIView");
  id journey = root ? AxFind(root, @"Setup journey", 0) : nil;
  if (!journey) return nil;
  // Its value is "position camera" while MERLIN_E2E_SETUP_SCROLL is set.
  id value = [journey accessibilityValue];
  NSArray<NSString*>* place = [value isKindOfClass:NSString.class] ? [value componentsSeparatedByString:@" "] : @[];
  if ([action isEqualToString:@"position"] || [action isEqualToString:@"camera"]) {
    if (place.count != 2) return nil;
    return [action isEqualToString:@"position"] ? place[0] : place[1];
  }
  NSRect bounds = window.contentView.bounds;
  NSPoint middle = NSMakePoint(NSMidX(bounds), NSMidY(bounds));
  if ([action hasPrefix:@"wheel "]) {
    NSPoint screen = [window convertPointToScreen:middle];
    CGFloat top = NSMaxY(NSScreen.screens.firstObject.frame);
    CGEventRef cg = CGEventCreateScrollWheelEvent(NULL, kCGScrollEventUnitPixel, 1, [[action substringFromIndex:6] intValue]);
    CGEventSetLocation(cg, CGPointMake(screen.x, top - screen.y));
    CGEventSetIntegerValueField(cg, kCGMouseEventWindowUnderMousePointer, window.windowNumber);
    CGEventSetIntegerValueField(cg, kCGMouseEventWindowUnderMousePointerThatCanHandleThisEvent, window.windowNumber);
    NSEvent* event = [NSEvent eventWithCGEvent:cg];
    CFRelease(cg);
    MoveGpuiPointer(root, window, middle);
    [root scrollWheel:event];
    return @"ok";
  }
  if ([action isEqualToString:@"escape"]) {
    NSString* escape = [NSString stringWithFormat:@"%C", (unichar)27];
    [NSApp postEvent:KeyEvent(window, escape, 53, 0) atStart:YES];
    return @"ok";
  }
  if ([action hasPrefix:@"press "]) {
    id control = AxFind(root, [action substringFromIndex:6], 0);
    if (!control || ![control isAccessibilityEnabled]) return nil;
    NSRect screen = [control accessibilityFrame];
    NSPoint point = [window convertPointFromScreen:NSMakePoint(NSMidX(screen), NSMidY(screen))];
    if (!NSPointInRect(point, bounds)) return nil;
    MoveGpuiPointer(root, window, point);
    [root mouseDown:PointerEvent(NSEventTypeLeftMouseDown, window, point)];
    [root mouseUp:PointerEvent(NSEventTypeLeftMouseUp, window, point)];
    return @"ok";
  }
  return nil;
}

static NSWindow* ShellWindow(void) {
  for (NSWindow* window in NSApp.windows) {
    if (window.level == NSNormalWindowLevel && ShellRoot(window)) return window;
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
static void MeasureTabLatency(NSWindow* window, NSString* title, NSString* answer) {
  const uint64_t start = clock_gettime_nsec_np(CLOCK_UPTIME_RAW);
  SendShortcuts(window, @[@"tab"]);
  dispatch_source_t poll = dispatch_source_create(DISPATCH_SOURCE_TYPE_TIMER, 0, 0, dispatch_get_main_queue());
  dispatch_source_set_timer(poll, DISPATCH_TIME_NOW, NSEC_PER_MSEC, 0);
  dispatch_source_set_event_handler(poll, ^{
    id card = AxFind(ShellRoot(window), title, 0);
    BOOL selected = [[card accessibilityValue] isEqual:@YES];
    double ms = (clock_gettime_nsec_np(CLOCK_UPTIME_RAW) - start) / 1e6;
    if (selected || ms > 5000) {
      dispatch_source_cancel(poll);
      NSString* result = selected ? [NSString stringWithFormat:@"%.2f", ms] : @"no highlight";
      [result writeToFile:answer atomically:YES encoding:NSUTF8StringEncoding error:nil];
    }
  });
  dispatch_resume(poll);
}

static void WatchPointer(NSString* path) {
  InstallTestPointer();
  [NSTimer scheduledTimerWithTimeInterval:0.05 repeats:YES block:^(NSTimer* timer) {
    NSString* action = [NSString stringWithContentsOfFile:path encoding:NSUTF8StringEncoding error:nil];
    if (!action.length) return;
    NSWindow* window = ShellWindow();
    if (!window) return;
    [NSFileManager.defaultManager removeItemAtPath:path error:nil];
    NSView* root = ShellRoot(window);
    root.hidden = NO;
    NSView* content = window.contentView;
    NSArray<NSString*>* words = [action componentsSeparatedByString:@" "];
    NSString* verb = words.firstObject;
    NSPoint (^at)(void) = ^{
      CGFloat x = words[1].doubleValue, y = words[2].doubleValue;
      return [content convertPoint:NSMakePoint(x, NSHeight(content.bounds) - y) toView:nil];
    };
    NSString* rest = words.count > 1 ? [action substringFromIndex:verb.length + 1] : @"";
    NSString* result = @"ok";
    BOOL gpui = IsGpuiRoot(root);
    if (gpui && [verb isEqualToString:@"probe"]) {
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
    } else if (gpui && [verb isEqualToString:@"click"]) {
      // A press GPUI's view gets as a background window's first click would.
      // The pointer gets there first, as a hand's would: GPUI presses what
      // the pointer is over.
      NSPoint point = at();
      MoveGpuiPointer(root, window, point);
      [root mouseDown:PointerEvent(NSEventTypeLeftMouseDown, window, point)];
      [root mouseUp:PointerEvent(NSEventTypeLeftMouseUp, window, point)];
    } else if (gpui && [verb isEqualToString:@"drag"] && (words.count == 5 || words.count == 6)) {
      // A press at one point carried to another over a fifth of a second, as
      // a hand drags, then held there for the milliseconds given, if any:
      // the moves come a frame apart, after this answers.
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
          });
        });
      }
    } else if (gpui && [verb isEqualToString:@"type"]) {
      // A background window gets no keys from the window server: its view
      // is handed them, a character at a time, as a keyboard would send them.
      for (NSUInteger i = 0; i < rest.length; i++) {
        NSString* character = [rest substringWithRange:NSMakeRange(i, 1)];
        [root keyDown:KeyEvent(window, character, 0, 0)];
      }
    } else if (gpui && [verb isEqualToString:@"shortcut"]) {
      result = SendShortcuts(window, [rest componentsSeparatedByString:@" "]);
    } else if (gpui && [verb isEqualToString:@"tab-latency"]) {
      MeasureTabLatency(window, rest, [path stringByAppendingString:@".result"]);
      result = nil;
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
        NSEvent* event = KeyEvent(window, name, 0, NSEventModifierFlagCommand);
        if (![NSApp.mainMenu performKeyEquivalent:event] && ![root performKeyEquivalent:event]) [root keyDown:event];
      } else if (!key) {
        result = @"unknown key";
      } else {
        NSEvent* event = KeyEvent(window, key[0], [key[1] unsignedShortValue], command ? NSEventModifierFlagCommand : 0);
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

__attribute__((constructor)) static void MerlinTestInBackground(void) {
  // Helpers (renderers, GPU, utilities) never see this library: the browser
  // removes the variable before it launches any of them.
  unsetenv("DYLD_INSERT_LIBRARIES");
  char** argv = *_NSGetArgv();
  for (int i = 1; i < *_NSGetArgc(); ++i) {
    if (strncmp(argv[i], "--type=", 7) == 0) return;
  }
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
                NSString* sight = NSProcessInfo.processInfo.environment[@"MERLIN_E2E_PIP_SIGHT"];
                if (sight) WatchPictureInPictureWindow(sight);
                NSString* scroll = NSProcessInfo.processInfo.environment[@"MERLIN_E2E_SETUP_SCROLL"];
                if (scroll) WatchSetupScroll(scroll);
                if ([NSProcessInfo.processInfo.environment[@"MERLIN_E2E_ANSWER_VISIBLE_PROMPT"] isEqual:@"1"])
                  AnswerVisiblePrompt();
                NSString* pointer = NSProcessInfo.processInfo.environment[@"MERLIN_E2E_POINTER"];
                if (pointer) WatchPointer(pointer);
                NSString* flight = NSProcessInfo.processInfo.environment[@"MERLIN_E2E_OPENING_DRAG"];
                if (flight) WatchOpeningDrag(flight);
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
