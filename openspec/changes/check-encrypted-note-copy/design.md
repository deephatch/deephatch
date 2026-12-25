## Decisions

The parent generates a temporary SDK wrapping key and a synthetic personal note in a newly created test directory. Only an SDK EncString wrapping the complete serialized encrypted Cipher reaches each file, keeping even SDK metadata inside the envelope. The test uses the prior field-level note checks and their closed fixture shape.

Each worker starts the same test executable with a fresh key store. The parent supplies only the temporary wrapping key over a stdin pipe. No key appears in arguments, environment or test diagnostics. Child output is discarded and distinct exit statuses confirm a worker actually ran.

The writer opens the original, assigns a separate fixed synthetic ID, changes the body and clears the item key so the SDK generates another. The duplicate Unicode title deliberately tests identity. Exclusive creation prevents truncating an existing path. The one-shot publication consumes its attempt before opening the file. After syncing the copy the harness suppresses acknowledgement, checks another name cannot be attempted, then exits.

Two subsequent readers independently reconstruct the full expected views and require different keys. The parent checks ciphertext byte equality, file count, wrong-key rejection, swapped identities and protection against writing over the original.

## Limits

Only the parent keeps the key between workers. This is a process restart exercise inside one test run. It does not prove durable key management, memory erasure, atomic visibility, recovery from partial writes or power loss, or an authenticated server acknowledgement. No live service or application writes participate.
