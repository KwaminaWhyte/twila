import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:peoplesearch/api.dart';
import 'package:peoplesearch/screens/people.dart';

const _people = [
  Person(id: 1, name: 'Kofi Boateng', team: 'Design'),
  Person(id: 2, name: 'Ama Mensah', team: 'Engineering'),
  Person(id: 3, name: 'kwame ofori', team: 'Sales'),
];

Future<List<Person>> _fakeLoad() async => _people;

void main() {
  testWidgets('lists each person with their team underneath', (tester) async {
    await tester.pumpWidget(MaterialApp(home: const People(loadPeople: _fakeLoad)));
    await tester.pumpAndSettle();

    expect(find.text('Kofi Boateng'), findsOneWidget);
    expect(find.text('Design'), findsOneWidget);
    expect(find.text('Ama Mensah'), findsOneWidget);
    expect(find.text('Engineering'), findsOneWidget);
  });

  testWidgets('search is case-insensitive and filters as you type', (tester) async {
    await tester.pumpWidget(MaterialApp(home: const People(loadPeople: _fakeLoad)));
    await tester.pumpAndSettle();

    await tester.enterText(find.byType(TextField), 'KOFI');
    await tester.pump();
    expect(find.text('Kofi Boateng'), findsOneWidget);
    expect(find.text('Ama Mensah'), findsNothing);

    await tester.enterText(find.byType(TextField), 'KWAME');
    await tester.pump();
    expect(find.text('kwame ofori'), findsOneWidget);
    expect(find.text('Kofi Boateng'), findsNothing);
  });

  testWidgets('shows "No one matches" when nothing matches', (tester) async {
    await tester.pumpWidget(MaterialApp(home: const People(loadPeople: _fakeLoad)));
    await tester.pumpAndSettle();

    await tester.enterText(find.byType(TextField), 'zzz');
    await tester.pump();
    expect(find.text('No one matches'), findsOneWidget);
    expect(find.text('Kofi Boateng'), findsNothing);
  });
}
