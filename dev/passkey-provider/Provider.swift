// Typecheck only. This class is never installed, instantiated or invoked.
import AuthenticationServices

@MainActor
final class Provider: ASCredentialProviderViewController {
    private let policy = Policy()

    private func refuse(_ route: Route) {
        policy.handle(route) { error in
            extensionContext.cancelRequest(withError: error)
        }
    }

    override func prepareCredentialList(for _: [ASCredentialServiceIdentifier],
                                        requestParameters _: ASPasskeyCredentialRequestParameters) {
        refuse(.credentialList(hasPasskeyParameters: true))
    }

    override func prepareInterface(forPasskeyRegistration request: any ASCredentialRequest) {
        refuse(.registrationRequest(request.type))
    }

    override func performWithoutUserInteractionIfPossible(passkeyRegistration request: ASPasskeyCredentialRequest) {
        refuse(.registrationRequest(request.type))
    }

    override func provideCredentialWithoutUserInteraction(for request: any ASCredentialRequest) {
        refuse(.selectedCredential(request.type))
    }

    override func prepareInterfaceToProvideCredential(for request: any ASCredentialRequest) {
        refuse(.selectedCredential(request.type))
    }

    override func prepareCredentialList(for _: [ASCredentialServiceIdentifier]) {
        refuse(.credentialList(hasPasskeyParameters: false))
    }

    override func prepareOneTimeCodeCredentialList(for _: [ASCredentialServiceIdentifier]) {
        refuse(.unsupported)
    }
}
