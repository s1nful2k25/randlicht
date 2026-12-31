#import <AppKit/AppKit.h>
#include <stdbool.h>
#import <Foundation/Foundation.h>
#import <CoreGraphics/CoreGraphics.h>
#import <ScreenCaptureKit/ScreenCaptureKit.h>
#import <CoreMedia/CoreMedia.h>
#import <CoreVideo/CoreVideo.h>
#import <signal.h>
#import <math.h>

// Only the platform lifecycle and the latest retained frame live on this side of the ABI.
@interface RLStream : NSObject<SCStreamOutput,SCStreamDelegate> {
@public
    CVPixelBufferRef latest;
    BOOL failed;
}
@property(strong) SCStream *stream;
@end
@implementation RLStream
- (void)stream:(SCStream *)stream didStopWithError:(NSError *)error {
    @synchronized(self) { failed=YES; }
}
- (void)stream:(SCStream *)stream didOutputSampleBuffer:(CMSampleBufferRef)sample
        ofType:(SCStreamOutputType)type {
    if(type!=SCStreamOutputTypeScreen || !CMSampleBufferIsValid(sample)) return;
    NSArray *a=(__bridge NSArray *)CMSampleBufferGetSampleAttachmentsArray(sample,false);
    NSDictionary *meta=a.firstObject;
    NSNumber *status=meta[SCStreamFrameInfoStatus];
    if(!status || status.integerValue!=SCFrameStatusComplete) return;
    CVPixelBufferRef image=CMSampleBufferGetImageBuffer(sample);
    if(!image || CVPixelBufferGetPixelFormatType(image)!=kCVPixelFormatType_32BGRA) return;
    @synchronized(self) {
        if(latest) CVPixelBufferRelease(latest);
        latest=CVPixelBufferRetain(image);
    }
}
- (void)dealloc {
    if(latest) CVPixelBufferRelease(latest);
}
@end

void rl_signal(void (*handler)(int)) { signal(SIGINT,handler); }

typedef struct { uint32_t id; int32_t x,y,w,h; } RLScreen;
int rl_screens(RLScreen *out,uint32_t capacity) {
    CGDirectDisplayID ids[64];
    uint32_t n=0;
    if(CGGetActiveDisplayList(MIN(capacity,64u),ids,&n)!=kCGErrorSuccess) return -1;
    for(uint32_t i=0;i<n;i++) {
        CGRect r=CGDisplayBounds(ids[i]);
        out[i]=(RLScreen){ids[i],(int32_t)r.origin.x,(int32_t)r.origin.y,
                         (int32_t)r.size.width,(int32_t)r.size.height};
    }
    return (int)n;
}
static BOOL waitFor(dispatch_semaphore_t sem) {
    NSDate *end=[NSDate dateWithTimeIntervalSinceNow:10];
    while(dispatch_semaphore_wait(sem,DISPATCH_TIME_NOW)!=0){
        if(end.timeIntervalSinceNow<=0) return NO;
        CFRunLoopRunInMode(kCFRunLoopDefaultMode,0.01,true);
    }
    return YES;
}
void *rl_start(uint32_t displayID,int fps) {
    @autoreleasepool {
        if(!CGPreflightScreenCaptureAccess() && !CGRequestScreenCaptureAccess()) return NULL;
        dispatch_semaphore_t found=dispatch_semaphore_create(0);
        __block SCDisplay *display=nil;
        [SCShareableContent getShareableContentExcludingDesktopWindows:NO onScreenWindowsOnly:YES
            completionHandler:^(SCShareableContent *content,NSError *error) {
                for(SCDisplay *d in content.displays) {
                    if(d.displayID==displayID){display=d;break;}
                }
                dispatch_semaphore_signal(found);
            }];
        if(!waitFor(found) || !display) return NULL;
        SCContentFilter *filter=[[SCContentFilter alloc] initWithDisplay:display excludingWindows:@[]];
        SCStreamConfiguration *cfg=[SCStreamConfiguration new];
        double scale=MIN(1.,640./MAX(display.width,display.height));
        cfg.width=MAX(2,2*lround(display.width*scale/2.));
        cfg.height=MAX(2,2*lround(display.height*scale/2.));
        cfg.pixelFormat=kCVPixelFormatType_32BGRA;
        cfg.showsCursor=NO;
        cfg.capturesAudio=NO;
        cfg.minimumFrameInterval=CMTimeMake(1,fps);
        cfg.queueDepth=3;
        RLStream *obj=[RLStream new];
        obj.stream=[[SCStream alloc] initWithFilter:filter configuration:cfg delegate:obj];
        dispatch_queue_t q=dispatch_queue_create("randlicht.screen",DISPATCH_QUEUE_SERIAL);
        NSError *err=nil;
        if(![obj.stream addStreamOutput:obj type:SCStreamOutputTypeScreen sampleHandlerQueue:q error:&err]) return NULL;
        dispatch_semaphore_t started=dispatch_semaphore_create(0);
        __block BOOL ok=NO;
        [obj.stream startCaptureWithCompletionHandler:^(NSError *error) {
            ok=(error==nil);
            dispatch_semaphore_signal(started);
        }];
        if(!waitFor(started) || !ok) {
            [obj.stream stopCaptureWithCompletionHandler:nil];
            [obj.stream removeStreamOutput:obj type:SCStreamOutputTypeScreen error:NULL];
            return NULL;
        }
        return (__bridge_retained void *)obj;
    }
}
typedef void (*RLRead)(void *,const uint8_t *,size_t,size_t,size_t);
int rl_read(void *handle,void *context,RLRead callback) {
    @autoreleasepool {
        RLStream *obj=(__bridge RLStream *)handle;
        CVPixelBufferRef buf=NULL;
        @synchronized(obj) {
            if(obj->failed) return -1;
            buf=obj->latest;
            obj->latest=NULL;
        }
        if(!buf) return 0;
        if(CVPixelBufferLockBaseAddress(buf,kCVPixelBufferLock_ReadOnly)!=kCVReturnSuccess){
            CVPixelBufferRelease(buf);
            return -1;
        }
        const uint8_t *base=CVPixelBufferGetBaseAddress(buf);
        if(base) callback(context,base,CVPixelBufferGetBytesPerRow(buf),
                          CVPixelBufferGetWidth(buf),CVPixelBufferGetHeight(buf));
        CVPixelBufferUnlockBaseAddress(buf,kCVPixelBufferLock_ReadOnly);
        CVPixelBufferRelease(buf);
        return base?1:-1;
    }
}
void rl_stop(void *handle) {
    @autoreleasepool {
        RLStream *obj=(__bridge_transfer RLStream *)handle;
        [obj.stream removeStreamOutput:obj type:SCStreamOutputTypeScreen error:NULL];
        [obj.stream stopCaptureWithCompletionHandler:nil];
    }
}

void rl_observe(void (*cb)(uint8_t,bool)) {
    NSNotificationCenter *c = NSWorkspace.sharedWorkspace.notificationCenter;
    [c addObserverForName:NSWorkspaceWillSleepNotification object:nil queue:nil
        usingBlock:^(NSNotification *note){cb(1,true);}];
    [c addObserverForName:NSWorkspaceDidWakeNotification object:nil queue:nil
        usingBlock:^(NSNotification *note){cb(1,false);}];
    [c addObserverForName:NSWorkspaceScreensDidSleepNotification object:nil queue:nil
        usingBlock:^(NSNotification *note){cb(2,true);}];
    [c addObserverForName:NSWorkspaceScreensDidWakeNotification object:nil queue:nil
        usingBlock:^(NSNotification *note){cb(2,false);}];
}

// Keep the menu target and status item alive for the lifetime of the app.
@interface RLStatus : NSObject
@property(strong) NSStatusItem *item;
@property(strong) NSMenuItem *toggle;
@end
static RLStatus *statusItem;
static void (*rlCommand)(int);
@implementation RLStatus
- (void)selectItem:(NSMenuItem *)sender {
    if (sender.tag == 1) [NSApp activateIgnoringOtherApps:YES];
    rlCommand((int)sender.tag);
}
- (NSMenuItem *)add:(NSString *)title tag:(NSInteger)tag {
    NSMenuItem *item = [self.item.menu addItemWithTitle:title
                        action:@selector(selectItem:) keyEquivalent:@""];
    item.target = self;
    item.tag = tag;
    return item;
}
@end
bool rl_tray(void (*command)(int)) {
    rlCommand = command;
    statusItem = [RLStatus new];
    statusItem.item = [NSStatusBar.systemStatusBar statusItemWithLength:NSVariableStatusItemLength];
    NSStatusBarButton *button = statusItem.item.button;
    if (!button) return false;
    button.image = [NSImage imageWithSystemSymbolName:@"display" accessibilityDescription:@"Randlicht"];
    if (!button.image) button.title = @"Randlicht";
    button.toolTip = @"Randlicht";
    statusItem.item.menu = [NSMenu new];
    [statusItem add:@"Randlicht öffnen" tag:1];
    statusItem.toggle = [statusItem add:@"Live starten" tag:2];
    [statusItem.item.menu addItem:NSMenuItem.separatorItem];
    [statusItem add:@"Beenden" tag:3];
    [NSNotificationCenter.defaultCenter addObserverForName:NSWindowDidMiniaturizeNotification
        object:nil queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *note){
            NSWindow *window = note.object;
            if ([window.title isEqualToString:@"Randlicht"]) rlCommand(4);
        }];
    return true;
}
void rl_running(bool running) {
    statusItem.toggle.title = running ? @"Ausgabe stoppen" : @"Live starten";
}
