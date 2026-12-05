// Swift face of the phone engine (mobile/core, Rust): label library, editing, rendering,
// print jobs, and account calls. Every call is JSON in, JSON out; calls block, so the app
// makes them off the main thread.
import CLabelCore
import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif

public enum CoreError: Error, LocalizedError, Equatable {
    case failed(String)
    public var errorDescription: String? {
        switch self {
        case .failed(let message): return message
        }
    }
}

/// A JSON value as the engine returns it.
public typealias JSON = Any

public enum Core {
    /// Starts the engine with the app's folders. Call once, before anything else.
    public static func start(files: URL, cache: URL, fonts: URL? = nil) throws {
        try FileManager.default.createDirectory(at: files, withIntermediateDirectories: true)
        try FileManager.default.createDirectory(at: cache, withIntermediateDirectories: true)
        Network.install()
        if let message = ll_start(files.path, cache.path, fonts?.path ?? "") {
            defer { ll_free(message) }
            throw CoreError.failed(String(cString: message))
        }
    }

    /// An engine call (see `engine_call` in ffi.rs).
    @discardableResult
    public static func engine(_ method: String, _ args: [String: Any] = [:]) throws -> JSON {
        try answer(ll_engine(method, try encode(args)))
    }

    /// An account call (see `dispatch` in cloud.rs).
    @discardableResult
    public static func cloud(_ method: String, _ args: [String: Any] = [:]) throws -> JSON {
        try answer(ll_cloud(method, try encode(args)))
    }

    static func encode(_ args: [String: Any]) throws -> String {
        let data = try JSONSerialization.data(withJSONObject: args)
        return String(decoding: data, as: UTF8.self)
    }

    static func answer(_ raw: UnsafeMutablePointer<CChar>?) throws -> JSON {
        guard let raw else { throw CoreError.failed("The engine gave no answer") }
        defer { ll_free(raw) }
        let text = String(cString: raw)
        let object = try JSONSerialization.jsonObject(with: Data(text.utf8), options: [.fragmentsAllowed])
        guard let reply = object as? [String: Any] else { throw CoreError.failed("Unreadable answer") }
        if let error = reply["error"] as? String { throw CoreError.failed(error) }
        return reply["ok"] ?? NSNull()
    }
}

/// A rendered page: RGBA pixels.
public struct Page {
    public let width: Int
    public let height: Int
    public let rgba: Data
}

public extension Core {
    static func render(page: Int, dpi: Double) throws -> Page {
        let r = try engine("render", ["index": page, "dpi": dpi]) as? [String: Any] ?? [:]
        guard let w = r["width"] as? Int, let h = r["height"] as? Int, let b64 = r["rgba"] as? String, let data = Data(base64Encoded: b64) else {
            throw CoreError.failed("No page")
        }
        return Page(width: w, height: h, rgba: data)
    }

    /// The printer's bytes for the open label (`options` as the Android app sends them).
    static func printJob(_ options: [String: Any]) throws -> Data {
        let r = try engine("encode", ["options": options]) as? [String: Any] ?? [:]
        guard let b64 = r["job"] as? String, let data = Data(base64Encoded: b64) else { throw CoreError.failed("No print job") }
        return data
    }
}

/// The engine's network for account calls: synchronous HTTP over URLSession (the engine
/// calls it from the thread that made the account call, never the main thread).
enum Network {
    static let session: URLSession = {
        let config = URLSessionConfiguration.ephemeral
        config.timeoutIntervalForRequest = 30
        return URLSession(configuration: config)
    }()

    static func install() {
        ll_set_http(nil, { _, url, contentType, body, bodyLen, out, outLen in
            var request = URLRequest(url: URL(string: String(cString: url!))!)
            request.httpMethod = "POST"
            request.setValue(String(cString: contentType!), forHTTPHeaderField: "Content-Type")
            request.httpBody = body.map { Data(bytes: $0, count: bodyLen) } ?? Data()
            return Network.run(request, out, outLen)
        }, { _, url, out, outLen in
            Network.run(URLRequest(url: URL(string: String(cString: url!))!), out, outLen)
        }, { pointer in
            free(pointer)
        })
    }

    /// Runs a request and hands the body (or an error message) back through malloc'd memory.
    static func run(_ request: URLRequest, _ out: UnsafeMutablePointer<UnsafeMutablePointer<UInt8>?>?, _ outLen: UnsafeMutablePointer<Int>?) -> Int32 {
        let done = DispatchSemaphore(value: 0)
        var result: Result<Data, Error> = .failure(CoreError.failed("No answer"))
        session.dataTask(with: request) { data, response, error in
            // Error answers carry a JSON body with the reason; the engine reads it.
            if let error {
                result = .failure(error)
            } else if let http = response as? HTTPURLResponse, http.statusCode >= 400, request.httpMethod == "GET" {
                result = .failure(CoreError.failed("Download failed (\(http.statusCode))"))
            } else {
                result = .success(data ?? Data())
            }
            done.signal()
        }.resume()
        done.wait()
        let (status, bytes): (Int32, Data) = {
            switch result {
            case .success(let data): return (0, data)
            case .failure(let error): return (1, Data(error.localizedDescription.utf8))
            }
        }()
        let buffer = malloc(max(bytes.count, 1))!.assumingMemoryBound(to: UInt8.self)
        bytes.copyBytes(to: buffer, count: bytes.count)
        out?.pointee = buffer
        outLen?.pointee = bytes.count
        return status
    }
}
