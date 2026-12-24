// Chromium, which shows web pages, only works in an app whose NSApplication has
// this property. Copied from frontend/utility/platform-osx.mm of OBS Studio,
// (c) OBS Project and contributors, GPL-2.0-or-later. Qt works with it.

#import <AppKit/AppKit.h>

@protocol CrAppProtocol
- (BOOL)isHandlingSendEvent;
@end

@interface TwinFrameApplication : NSApplication <CrAppProtocol>
@property (nonatomic, getter=isHandlingSendEvent) BOOL handlingSendEvent;
@end

@implementation TwinFrameApplication

- (void)sendEvent:(NSEvent *)event
{
    _handlingSendEvent = YES;
    [super sendEvent:event];
    _handlingSendEvent = NO;
}

@end

void createMacApplication()
{
    [TwinFrameApplication sharedApplication];
}
