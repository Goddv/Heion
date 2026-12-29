// The Rust worker owns a reader from open to close. Pull video samples only:
// there is no audio session, display layer, or playback clock in AVFoundation.
#import <AVFoundation/AVFoundation.h>
#import <CoreImage/CoreImage.h>

// egui uploads sRGB bytes. Passing nil here leaves Core Image's linear
// working values in the bitmap, crushing shadows in the original footage.
static CGColorSpaceRef heion_aerial_srgb(void) {
    static CGColorSpaceRef space;
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    });
    return space;
}

@interface HeionAerialReader : NSObject
@property(nonatomic, strong) AVAssetReader *reader;
@property(nonatomic, strong) AVAssetReaderTrackOutput *output;
@property(nonatomic, strong) CIContext *context;
@property(nonatomic) size_t width;
@property(nonatomic) size_t height;
@end

@implementation HeionAerialReader
- (void)dealloc {
    [_reader cancelReading];
}
@end

void *heion_aerial_open(const char *path, double start, size_t *width, size_t *height, float *fps) {
    @autoreleasepool {
        @try {
            NSURL *url = [NSURL fileURLWithFileSystemRepresentation:path isDirectory:NO relativeToURL:nil];
            AVURLAsset *asset = [AVURLAsset URLAssetWithURL:url options:nil];
            __block AVAssetTrack *track = nil;
            dispatch_semaphore_t loaded = dispatch_semaphore_create(0);
            [asset loadTracksWithMediaType:AVMediaTypeVideo completionHandler:^(NSArray *tracks, NSError *error) {
                track = error ? nil : tracks.firstObject;
                dispatch_semaphore_signal(loaded);
            }];
            if (dispatch_semaphore_wait(loaded, dispatch_time(DISPATCH_TIME_NOW, 10 * NSEC_PER_SEC))) {
                return NULL;
            }
            CGSize size = track.naturalSize;
            if (!(size.width > 0 && size.width <= 8192 && size.height > 0 && size.height <= 8192)) {
                return NULL;
            }
            HeionAerialReader *movie = [HeionAerialReader new];
            movie.reader = [[AVAssetReader alloc] initWithAsset:asset error:nil];
            if (start > 0) {
                movie.reader.timeRange = CMTimeRangeMake(CMTimeMakeWithSeconds(start, 60000), kCMTimePositiveInfinity);
            }
            // Let the hardware decoder keep its native YUV surfaces until
            // Core Image scales them, avoiding a full-size RGBA copy.
            NSDictionary *settings = @{
                (id)kCVPixelBufferPixelFormatTypeKey: @(kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange)
            };
            movie.output = [[AVAssetReaderTrackOutput alloc] initWithTrack:track outputSettings:settings];
            movie.output.alwaysCopiesSampleData = NO;
            if (![movie.reader canAddOutput:movie.output]) return NULL;
            [movie.reader addOutput:movie.output];
            if (![movie.reader startReading]) return NULL;
            movie.context = [CIContext contextWithOptions:@{
                kCIContextCacheIntermediates: @NO, kCIContextPriorityRequestLow: @YES
            }];
            if (!movie.context) return NULL;
            double scale = fmin(1.0, 1440.0 / fmax(size.width, size.height));
            *width = movie.width = MAX(1, lround(size.width * scale));
            *height = movie.height = MAX(1, lround(size.height * scale));
            *fps = track.nominalFrameRate;
            return (__bridge_retained void *)movie;
        } @catch (NSException *exception) {
            return NULL;
        }
    }
}

// 1 for a complete RGBA frame, 0 at the end of the video, -1 on failure.
int heion_aerial_read(void *handle, uint8_t *rgba, size_t capacity) {
    @autoreleasepool {
        HeionAerialReader *movie = (__bridge HeionAerialReader *)handle;
        size_t stride = movie.width * 4;
        if (stride * movie.height > capacity) return -1;
        CMSampleBufferRef sample = NULL;
        @try {
            sample = [movie.output copyNextSampleBuffer];
            if (!sample) return movie.reader.status == AVAssetReaderStatusCompleted ? 0 : -1;
            CVPixelBufferRef buffer = CMSampleBufferGetImageBuffer(sample);
            if (!buffer) return -1;
            CIImage *image = [CIImage imageWithCVPixelBuffer:buffer];
            CGSize size = image.extent.size;
            if (!(size.width > 0 && size.height > 0)) return -1;
            CGAffineTransform resize = CGAffineTransformMakeScale(movie.width / size.width, movie.height / size.height);
            image = [image imageByApplyingTransform:resize];
            [movie.context render:image toBitmap:rgba rowBytes:stride
                bounds:CGRectMake(0, 0, movie.width, movie.height)
                format:kCIFormatRGBA8 colorSpace:heion_aerial_srgb()];
            return 1;
        } @catch (NSException *exception) {
            return -1;
        } @finally {
            if (sample) CFRelease(sample);
        }
    }
}

void heion_aerial_close(void *handle) {
    @autoreleasepool {
        HeionAerialReader *movie = (__bridge_transfer HeionAerialReader *)handle;
        (void)movie;
    }
}

// The caller supplies one tightly packed RGBA8 thumbnail. Scale to cover the
// tile, taking the centre of the square Sonoma poster rather than stretching it.
int heion_aerial_poster(const char *path, uint8_t *rgba, size_t width, size_t height) {
    @autoreleasepool {
        @try {
            NSURL *url = [NSURL fileURLWithFileSystemRepresentation:path isDirectory:NO relativeToURL:nil];
            CIImage *image = [CIImage imageWithContentsOfURL:url options:@{
                kCIImageApplyOrientationProperty: @YES
            }];
            CGSize size = image.extent.size;
            if (!(size.width > 0 && size.width <= 4096 && size.height > 0 && size.height <= 4096)) {
                return 0;
            }
            CGFloat scale = fmax(width / size.width, height / size.height);
            image = [image imageByApplyingTransform:CGAffineTransformMakeScale(scale, scale)];
            CGRect bounds = CGRectMake(CGRectGetMidX(image.extent) - width * 0.5,
                                       CGRectGetMidY(image.extent) - height * 0.5, width, height);
            CIContext *context = [CIContext contextWithOptions:@{kCIContextCacheIntermediates: @NO}];
            if (!context || !image) return 0;
            [context render:image toBitmap:rgba rowBytes:width * 4 bounds:bounds
                     format:kCIFormatRGBA8 colorSpace:heion_aerial_srgb()];
            return 1;
        } @catch (NSException *exception) {
            return 0;
        }
    }
}
