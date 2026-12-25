import AuthenticationServices

@main
struct Checks {
    @MainActor
    static func main() {
        precondition(Route.credentialList(hasPasskeyParameters: true) == .list)
        precondition(Route.credentialList(hasPasskeyParameters: false) == .unsupported)
        precondition(Route.registrationRequest(.passkeyRegistration) == .registration)
        precondition(Route.selectedCredential(.passkeyAssertion) == .assertion)
        precondition(Route.registrationRequest(.passkeyAssertion) == .unsupported)
        precondition(Route.selectedCredential(.passkeyRegistration) == .unsupported)
        for type in [ASCredentialRequestType.password, .oneTimeCode] {
            precondition(Route.registrationRequest(type) == .unsupported)
            precondition(Route.selectedCredential(type) == .unsupported)
        }

        let policy = Policy()
        let other = Policy()
        for route in Route.allCases {
            policy.lock()
            expect(policy.begin(route), route == .unsupported ? .unsupported : .unauthorized)
            checkCancellation(policy, route)
            policy.startSyntheticSession()
            checkCancellation(policy, route)
            if route == .unsupported {
                expect(policy.begin(route), .unsupported)
                continue
            }

            let old = ticket(policy, route)
            expect(policy.begin(route), .busy)
            checkCancellation(policy, route)
            policy.lock()
            precondition(policy.finish(old) == .stale)
            expect(policy.begin(route), .unauthorized)
            policy.startSyntheticSession()
            let delayed = ticket(policy, route)
            policy.lock()
            policy.startSyntheticSession()
            let current = ticket(policy, route)
            other.startSyntheticSession()
            let foreign = ticket(other, route)
            precondition(policy.finish(delayed) == .stale)
            precondition(policy.finish(foreign) == .stale)
            precondition(policy.finish(old) == .stale)
            precondition(policy.finish(current) == .probeOnly(route))
            precondition(policy.finish(current) == .stale)
            other.lock()

            let replaced = ticket(policy, route)
            policy.startSyntheticSession()
            precondition(policy.finish(replaced) == .stale)
        }
        print("Offline credential provider policy checks passed")
    }

    @MainActor
    private static func ticket(_ policy: Policy, _ route: Route) -> Policy.Ticket {
        guard case .success(let ticket) = policy.begin(route) else {
            preconditionFailure("Missing synthetic ticket")
        }
        precondition(ticket.route == route)
        return ticket
    }

    private static func expect(_ result: Result<Policy.Ticket, Policy.Refusal>, _ reason: Policy.Refusal) {
        guard case .failure(reason) = result else { preconditionFailure("Expected refusal") }
    }

    @MainActor
    private static func checkCancellation(_ policy: Policy, _ route: Route) {
        var count = 0
        policy.handle(route) { error in
            count += 1
            precondition(error.domain == ASExtensionErrorDomain)
            precondition(error.code == ASExtensionError.failed.rawValue)
            precondition(error.userInfo.isEmpty)
        }
        precondition(count == 1)
    }
}
