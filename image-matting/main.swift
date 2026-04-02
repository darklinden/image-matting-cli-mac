//
//  main.swift
//  image-matting
//
//  Created by x on 2026/4/2.
//

import Foundation
import Vision
import CoreImage
import CoreGraphics

let arguments = CommandLine.arguments

if arguments.count < 2 || arguments[1] == "--help" || arguments[1] == "-h" {
    print("Usage: image-matting <input_image_path> <output_image_path>")
    print("Example: image-matting /path/to/input.jpg /path/to/output.png")
    exit(0)
}

if #available(macOS 14.0, *) {}
else {
    print("Error: macOS version too old. Requires macOS 14.0 or later.")
    exit(-99)
}

let workingDirectory = FileManager.default.currentDirectoryPath

let inputPath = arguments[1]

var outputPath: String?
if arguments.count > 2 {
    outputPath = arguments[2]
}

let result = mattingProcessImage(
    inputPath: inputPath,
    outputPath: outputPath
)
switch result {
case -1:
    print("Error: Could not load input image at path: \(inputPath)")
    break
case -2:
    print("Error: Vision request failed for image: \(inputPath)")
    break
case -3:
    print("Error: No foreground instance found in image: \(inputPath)")
    break
case -4:
    print("Error: Mask generation failed for image: \(inputPath)")
    break
case -5:
    print("Error: Blend filter produced no output for image: \(inputPath)")
    break
case -6:
    print("Error: Failed to write output PNG")
    break
case 0:
    print("Matting succeeded")
    break
default:
    print("Matting failed with unknown error code \(result) for image: \(inputPath)")
    break
}


// MARK: - Single Image Matting
//
// Exported via @_cdecl so Rust `extern "C"` can call it directly.
//
// Parameters:
//   inputPath  – absolute file path to the source image (UTF-8, null-terminated)
//   outputPath – absolute file path where the result PNG will be written
//
// Returns:
//   0  -> success
//  -1  -> could not load input image
//  -2  -> Vision request failed
//  -3  -> no foreground instance found
//  -4  -> mask generation failed
//  -5  -> blend filter produced no output
//  -6  -> failed to write output PNG
//  -99 -> macOS version too old (requires 12.0+)

@available(macOS 14.0, *)
@_cdecl("matting_process_image")
public func mattingProcessImage(
    inputPath: String,
    outputPath: String?
) -> Int32 {
    
    // Build a file URL from the raw path string
    let inputURL: URL
    if inputPath.hasPrefix("file://") {
        guard let u = URL(string: inputPath) else { return -1 }
        inputURL = u
    } else if inputPath.hasPrefix("/") {
        inputURL = URL(fileURLWithPath: inputPath)
    } else {
        inputURL = URL(fileURLWithPath: workingDirectory).appendingPathComponent(inputPath)
    }
    
    var outputURL: URL?
    
    if outputPath != nil {
        if outputPath!.hasPrefix("file://") {
            outputURL = URL(string: outputPath!)
        } else if arguments[2].hasPrefix("/") {
            outputURL = URL(fileURLWithPath: outputPath!)
        } else {
            outputURL = URL(fileURLWithPath: workingDirectory).appendingPathComponent(outputPath!)
        }
    } else {
        // If output path is not provided, generate one in the same directory with a suffix
        outputURL = inputURL.deletingPathExtension().appendingPathExtension("matting.png")
    }
    
    guard let ciImage = CIImage(contentsOf: inputURL) else { return -1 }
    
    // --- Vision: foreground instance mask ---
    let request = VNGenerateForegroundInstanceMaskRequest()
    let handler = VNImageRequestHandler(ciImage: ciImage, options: [:])
    
    do {
        try handler.perform([request])
    } catch {
        return -2
    }
    
    guard let result = request.results?.first else { return -3 }
    
    let maskBuffer: CVPixelBuffer
    do {
        maskBuffer = try result.generateScaledMaskForImage(
            forInstances: result.allInstances,
            from: handler
        )
    } catch {
        return -4
    }
    
    // --- CIFilter: blend foreground over transparent background ---
    let maskImage = CIImage(cvPixelBuffer: maskBuffer)
    
    guard let blendFilter = CIFilter(name: "CIBlendWithMask") else { return -5 }
    blendFilter.setValue(ciImage,          forKey: kCIInputImageKey)
    blendFilter.setValue(maskImage,        forKey: kCIInputMaskImageKey)
    blendFilter.setValue(CIImage.empty(),  forKey: kCIInputBackgroundImageKey)
    
    guard let outputImage = blendFilter.outputImage else { return -5 }
    
    // --- Write RGBA PNG ---
    let context = CIContext(options: [.workingColorSpace: CGColorSpaceCreateDeviceRGB()])
    
    do {
        try context.writePNGRepresentation(
            of: outputImage,
            to: outputURL!,
            format: .RGBA8,
            colorSpace: CGColorSpaceCreateDeviceRGB()
        )
    } catch {
        return -6
    }
    
    return 0
}
