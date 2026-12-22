import * as SecureStore from 'expo-secure-store';

// Stored in the iOS Keychain / Android Keystore-backed storage, never in plain storage.
const PIN_KEY = 'user_pin';

const SECURE_OPTIONS: SecureStore.SecureStoreOptions = {
  // Readable only while the device is unlocked, and never migrated to other devices via backup.
  keychainAccessible: SecureStore.WHEN_UNLOCKED_THIS_DEVICE_ONLY,
};

export async function savePin(pin: string): Promise<void> {
  await SecureStore.setItemAsync(PIN_KEY, pin, SECURE_OPTIONS);
}

export async function getPin(): Promise<string | null> {
  return SecureStore.getItemAsync(PIN_KEY, SECURE_OPTIONS);
}
