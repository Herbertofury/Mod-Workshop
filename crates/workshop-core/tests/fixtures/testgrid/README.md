# Legacy TestGrid v1 fixture provenance

Exact original manifests from [Minecraft Mod Vault @52e8a4f79c298c0f9197a520ad9269dfc3eea74c](https://github.com/Herbertofury/Minecraft-Mod-Vault/tree/52e8a4f79c298c0f9197a520ad9269dfc3eea74c/testgrid/examples). Only the test harness replaces runtime executable and workingDirectory with an explicit absolute executable and isolated temp directory. The JSON files themselves are copied unchanged. Historical evidence hash for Linux: ed8dcb81cee3421066b89208395a8a49f1fe1f4a3b8dda8902ae6123d59ec9d7. Original file blobs:

- linux-self-test.json: `c2e09b31389a585ccb7aa492dd2dc5f9095c32d4`
- windows-self-test.json: `0b068feb219f829355886761467c9e7c15747b78`
- java-server.json: `6dda7f0a246ce54328f3b1351daa0f229e025e1b`
- bedrock-server.json: `af211e7335661fb1abc90404f8a3058a525cb5e4`

The native finite runner qualifies generic readiness-prefix + post-exit assertions only. Java and Bedrock manifests must be accepted for inspection but rejected before execution until their real adapters are qualified. No actual game or process-tree containment is established by these tests.
