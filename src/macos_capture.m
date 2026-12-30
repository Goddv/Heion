#import <AVFoundation/AVFoundation.h>
#include <stdbool.h>

// Called only after site approval. The Rust side owns the request on the main
// thread and may cancel it while the user is responding to the macOS prompt.
void heion_authorize_capture(bool camera, const void *context,
                             void (*answer)(const void *, bool)) {
    @autoreleasepool {
        void (^finish)(BOOL) = ^(BOOL granted) {
            dispatch_async(dispatch_get_main_queue(), ^{
                answer(context, granted);
            });
        };

        // macOS terminates clients without a usage description. In particular
        // a plain Cargo executable runs without Heion.app's Info.plist.
        NSString *key = camera ? @"NSCameraUsageDescription" : @"NSMicrophoneUsageDescription";
        id reason = [NSBundle.mainBundle objectForInfoDictionaryKey:key];
        if (![reason isKindOfClass:NSString.class] || ![reason length]) {
            finish(NO);
            return;
        }

        AVMediaType type = camera ? AVMediaTypeVideo : AVMediaTypeAudio;
        switch ([AVCaptureDevice authorizationStatusForMediaType:type]) {
            case AVAuthorizationStatusAuthorized:
                finish(YES);
                break;
            case AVAuthorizationStatusNotDetermined:
                [AVCaptureDevice requestAccessForMediaType:type completionHandler:finish];
                break;
            default:
                finish(NO);
        }
    }
}
