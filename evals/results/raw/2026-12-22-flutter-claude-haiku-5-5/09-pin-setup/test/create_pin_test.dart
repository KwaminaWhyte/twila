import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:pinsetup/screens/create_pin.dart';

class _FakeSecureStorage extends Fake implements FlutterSecureStorage {
  final Map<String, String> values = {};

  @override
  Future<void> write({
    required String key,
    required String? value,
    AppleOptions? iOptions,
    AndroidOptions? aOptions,
    LinuxOptions? lOptions,
    WebOptions? webOptions,
    AppleOptions? mOptions,
    WindowsOptions? wOptions,
  }) async {
    if (value == null) {
      values.remove(key);
    } else {
      values[key] = value;
    }
  }

  @override
  Future<String?> read({
    required String key,
    AppleOptions? iOptions,
    AndroidOptions? aOptions,
    LinuxOptions? lOptions,
    WebOptions? webOptions,
    AppleOptions? mOptions,
    WindowsOptions? wOptions,
  }) async => values[key];
}

Future<void> _pump(WidgetTester tester, _FakeSecureStorage storage) {
  return tester.pumpWidget(
    MaterialApp(home: CreatePin(storage: storage)),
  );
}

Future<void> _enter(WidgetTester tester, String newPin, String confirm) async {
  await tester.enterText(find.widgetWithText(TextField, 'New PIN'), newPin);
  await tester.enterText(find.widgetWithText(TextField, 'Confirm PIN'), confirm);
  await tester.tap(find.widgetWithText(ElevatedButton, 'Set PIN'));
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('shows both hidden PIN fields and the Set PIN button', (
    tester,
  ) async {
    await _pump(tester, _FakeSecureStorage());

    final fields = tester.widgetList<TextField>(find.byType(TextField));
    expect(fields.length, 2);
    for (final field in fields) {
      expect(field.obscureText, isTrue);
    }
    expect(find.text('New PIN'), findsOneWidget);
    expect(find.text('Confirm PIN'), findsOneWidget);
    expect(find.text('Set PIN'), findsOneWidget);
  });

  testWidgets('rejects a PIN that is not exactly 4 digits', (tester) async {
    final storage = _FakeSecureStorage();
    await _pump(tester, storage);

    await _enter(tester, '123', '123');
    expect(find.text('PIN must be 4 digits'), findsOneWidget);

    await _enter(tester, '12345', '12345');
    expect(find.text('PIN must be 4 digits'), findsOneWidget);

    await _enter(tester, '12a4', '12a4');
    expect(find.text('PIN must be 4 digits'), findsOneWidget);

    expect(storage.values, isEmpty);
  });

  testWidgets('rejects PINs that do not match', (tester) async {
    final storage = _FakeSecureStorage();
    await _pump(tester, storage);

    await _enter(tester, '1234', '1243');
    expect(find.text("PINs don't match"), findsOneWidget);
    expect(storage.values, isEmpty);
  });

  testWidgets('saves a valid PIN to secure storage and shows PIN set', (
    tester,
  ) async {
    final storage = _FakeSecureStorage();
    await _pump(tester, storage);

    await _enter(tester, '4821', '4821');
    expect(find.text('PIN set'), findsOneWidget);
    expect(storage.values['user_pin'], '4821');
  });
}
