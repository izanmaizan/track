use objc2::{AnyThread, runtime::AnyObject};
use objc2_foundation::{NSArray, NSData, NSDictionary};
use objc2_vision::{
    VNImageOption, VNImageRequestHandler, VNRecognizeTextRequest, VNRequest,
    VNRequestTextRecognitionLevel,
};
use track_platform::Reading;

const GUESSES: usize = 5;

pub fn read_handwriting(png: &[u8]) -> Result<Vec<Reading>, String> {
    objc2::rc::autoreleasepool(|_| {
        let request = VNRecognizeTextRequest::new();
        request.setRecognitionLevel(VNRequestTextRecognitionLevel::Accurate);
        request.setUsesLanguageCorrection(false);
        let image = NSData::with_bytes(png);
        let options = NSDictionary::<VNImageOption, AnyObject>::new();
        let handler = VNImageRequestHandler::initWithData_options(
            VNImageRequestHandler::alloc(),
            &image,
            &options,
        );
        let request_ref: &VNRequest = &request;
        handler
            .performRequests_error(&NSArray::from_slice(&[request_ref]))
            .map_err(|error| error.localizedDescription().to_string())?;
        let lines = request.results().unwrap_or_default();
        Ok(lines
            .iter()
            .map(|line| {
                let area = unsafe { line.boundingBox() };
                let (left, bottom) = (area.origin.x as f32, area.origin.y as f32);
                let (width, height) = (area.size.width as f32, area.size.height as f32);
                Reading {
                    guesses: line
                        .topCandidates(GUESSES)
                        .iter()
                        .map(|guess| guess.string().to_string())
                        .collect(),
                    area: [left, 1.0 - bottom - height, left + width, 1.0 - bottom],
                }
            })
            .collect())
    })
}
