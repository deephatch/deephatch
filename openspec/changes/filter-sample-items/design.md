# Filter existing sample search results

## Scope

The renderer uses the kind already present on each native title-search summary. The sample has at most 25 items, within a single native result page. The filter can therefore narrow the entire returned set without requesting details or changing IPC. This approach makes no completeness claim for larger vaults. The local Vaultwarden client keeps its existing title search.

## Interaction

Use a labeled native select with **All types** and the 22 fixed offline categories. Its options stay available when a category has no items. Filter changes retain the title query and run the existing search path. That path clears selection and revealed content and invalidates outstanding work so stale results or details cannot replace the current view. Filtering is a presentation choice. Native session and selection checks continue to authorize access.

Keep the selector focused during changes. Tab enters matching results and Down from the title field still reaches the results directly. Keep the existing result order. Announce when the chosen type has no items or when the combination of title and type has no matches. The user can change the type or title without unlocking again.

Keep the choice across title changes, cancellation and retry. Reset on lock and Quick Access. A successful create, edit or import also restores **All types** so the resulting selection can be shown with its details hidden.

## Verification

Exercise combined title and type searches, delayed replies, empty categories, focus and keyboard navigation, resets and the absence of the control in the local client. The fixed smoke diagnostic uses only the label `filter` and never includes the title or selected type.
