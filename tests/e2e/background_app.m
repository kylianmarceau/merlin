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
static void AnswerVisiblePrompt(void) {
  [NSTimer scheduledTimerWithTimeInterval:0.1 repeats:YES block:^(NSTimer* timer) {
    for (NSWindow* window in NSApp.windows) {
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

static void WatchSetupScroll(NSString* path) {
  [NSTimer scheduledTimerWithTimeInterval:0.06 repeats:YES block:^(NSTimer* timer) {
    NSString* action = [NSString stringWithContentsOfFile:path encoding:NSUTF8StringEncoding error:nil];
    if (!action.length) return;
    for (NSWindow* window in NSApp.windows) {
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
        for (NSView* shell in content.subviews) {
          if (![NSStringFromClass(shell.class) isEqualToString:@"RCTRootView"]) continue;
          BOOL wasHidden = shell.hidden;
          shell.hidden = NO;
          target = [content.superview hitTest:point];
          shell.hidden = wasHidden;
          break;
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
