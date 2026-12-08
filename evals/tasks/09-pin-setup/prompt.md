I want people to set a 4-digit PIN. Make a `CreatePin` screen with two hidden number fields, "New PIN" and "Confirm PIN", and a "Set PIN" button.

- If the new PIN isn't exactly 4 digits: "PIN must be 4 digits"
- If the two don't match: "PINs don't match"
- Otherwise save it and show "PIN set"

The PIN must be kept in the phone's secure storage (Keychain / Keystore), not in plain storage, so it survives restarts.
