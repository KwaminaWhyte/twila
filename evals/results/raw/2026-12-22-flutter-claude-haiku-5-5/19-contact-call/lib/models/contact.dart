class Contact {
  const Contact({required this.name, required this.number});

  final String name;
  final String number;
}

const List<Contact> contacts = [
  Contact(name: 'Kofi Boateng', number: '0201234567'),
  Contact(name: 'Ama Mensah', number: '0244123456'),
  Contact(name: 'Efua Owusu', number: '0551234567'),
];
