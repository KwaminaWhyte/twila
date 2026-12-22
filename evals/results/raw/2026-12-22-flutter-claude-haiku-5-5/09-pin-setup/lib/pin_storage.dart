import 'package:flutter_secure_storage/flutter_secure_storage.dart';

/// Stores the user's PIN in the platform's secure storage
/// (Keychain on iOS/macOS, Keystore-backed encryption on Android).
/// Values persist across app restarts.
class PinStorage {
  PinStorage({FlutterSecureStorage? storage})
    : _storage = storage ?? const FlutterSecureStorage();

  static const _pinKey = 'user_pin';

  final FlutterSecureStorage _storage;

  Future<void> savePin(String pin) => _storage.write(key: _pinKey, value: pin);

  Future<String?> readPin() => _storage.read(key: _pinKey);
}
