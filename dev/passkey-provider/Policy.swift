// Only callback kinds enter the probe. No identity, challenge or service data.
import AuthenticationServices

enum Route: CaseIterable {
    case registration, assertion, list, unsupported

    static func credentialList(hasPasskeyParameters: Bool) -> Self {
        hasPasskeyParameters ? .list : .unsupported
    }

    static func registrationRequest(_ type: ASCredentialRequestType) -> Self {
        type == .passkeyRegistration ? .registration : .unsupported
    }

    static func selectedCredential(_ type: ASCredentialRequestType) -> Self {
        type == .passkeyAssertion ? .assertion : .unsupported
    }
}

@MainActor
final class Policy {
    // Object identity binds an outstanding operation to one owner. No counters
    // can wrap, and holding an old ticket cannot authorize a new operation.
    final class Ticket {
        let route: Route
        fileprivate init(_ route: Route) { self.route = route }
    }

    enum Refusal: Error, Equatable {
        case unauthorized, unsupported, busy, stale, probeOnly(Route)
    }

    private var authorized = false
    private var pending: Ticket?

    func lock() {
        authorized = false
        pending = nil
    }

    #if SYNTHETIC_PROVIDER_TEST
    func startSyntheticSession() {
        lock()
        authorized = true
    }
    #endif

    func begin(_ route: Route) -> Result<Ticket, Refusal> {
        guard route != .unsupported else { return .failure(.unsupported) }
        guard authorized else { return .failure(.unauthorized) }
        guard pending == nil else { return .failure(.busy) }
        let ticket = Ticket(route)
        pending = ticket
        return .success(ticket)
    }

    func finish(_ ticket: Ticket) -> Refusal {
        guard authorized, pending === ticket else { return .stale }
        pending = nil
        return .probeOnly(ticket.route)
    }

    // Even simulated authorization never produces a credential or a UI prompt.
    func handle(_ route: Route, cancel: (NSError) -> Void) {
        switch begin(route) {
        case .failure: break
        case .success(let ticket): _ = finish(ticket)
        }
        cancel(NSError(domain: ASExtensionErrorDomain, code: ASExtensionError.failed.rawValue))
    }
}
