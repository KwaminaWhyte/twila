class Product {
  const Product({required this.id, required this.name});

  /// Stable identifier used for storing favourites.
  final String id;

  /// Display name shown in the UI.
  final String name;
}

const List<Product> products = [
  Product(id: 'kente_scarf', name: 'Kente scarf'),
  Product(id: 'shea_butter', name: 'Shea butter'),
  Product(id: 'cocoa_powder', name: 'Cocoa powder'),
  Product(id: 'moringa_tea', name: 'Moringa tea'),
];
