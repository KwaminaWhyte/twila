import 'package:material_ui/material_ui.dart';

class ChooseCountry extends StatelessWidget {
  const ChooseCountry({super.key});

  static const List<String> countries = [
    'Ghana',
    'Nigeria',
    'Kenya',
    'South Africa',
  ];

  @override
  Widget build(BuildContext context) {
    return SafeArea(
      child: ListView(
        shrinkWrap: true,
        children: [
          for (final country in countries)
            ListTile(
              title: Text(country),
              onTap: () => Navigator.of(context).pop(country),
            ),
        ],
      ),
    );
  }
}
