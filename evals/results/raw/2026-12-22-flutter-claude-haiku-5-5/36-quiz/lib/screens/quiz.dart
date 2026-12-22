import 'package:material_ui/material_ui.dart';

import 'score_screen.dart';

class QuizQuestion {
  const QuizQuestion({
    required this.question,
    required this.options,
    required this.answer,
  });

  final String question;
  final List<String> options;
  final String answer;
}

const List<QuizQuestion> quizQuestions = [
  QuizQuestion(
    question: 'What is the capital of Ghana?',
    options: ['Kumasi', 'Accra', 'Tamale'],
    answer: 'Accra',
  ),
  QuizQuestion(
    question: 'How many days are in a week?',
    options: ['5', '7', '10'],
    answer: '7',
  ),
  QuizQuestion(
    question: 'Which is a primary colour?',
    options: ['Green', 'Red', 'Purple'],
    answer: 'Red',
  ),
];

class Quiz extends StatefulWidget {
  const Quiz({super.key});

  @override
  State<Quiz> createState() => _QuizState();
}

class _QuizState extends State<Quiz> {
  int _index = 0;
  int _score = 0;
  String? _selected;
  bool _showingScore = false;

  QuizQuestion get _current => quizQuestions[_index];

  bool get _isLast => _index == quizQuestions.length - 1;

  void _choose(String option) {
    if (_selected != null) return;
    setState(() {
      _selected = option;
      if (option == _current.answer) _score++;
    });
  }

  void _next() {
    if (_isLast) {
      setState(() => _showingScore = true);
      return;
    }
    setState(() {
      _index++;
      _selected = null;
    });
  }

  void _playAgain() {
    setState(() {
      _index = 0;
      _score = 0;
      _selected = null;
      _showingScore = false;
    });
  }

  @override
  Widget build(BuildContext context) {
    if (_showingScore) {
      return ScoreScreen(
        score: _score,
        total: quizQuestions.length,
        onPlayAgain: _playAgain,
      );
    }

    final question = _current;
    final answered = _selected != null;
    final correct = _selected == question.answer;

    return Scaffold(
      appBar: AppBar(title: const Text('Quiz')),
      body: Padding(
        padding: const EdgeInsets.all(24),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(
              question.question,
              style: Theme.of(context).textTheme.headlineSmall,
              textAlign: TextAlign.center,
            ),
            const SizedBox(height: 24),
            for (final option in question.options)
              Padding(
                padding: const EdgeInsets.symmetric(vertical: 6),
                child: ElevatedButton(
                  onPressed: answered ? null : () => _choose(option),
                  child: Text(option),
                ),
              ),
            const SizedBox(height: 16),
            if (answered)
              Text(
                correct
                    ? 'Correct!'
                    : 'Not quite: the answer is ${question.answer}',
                style: Theme.of(context).textTheme.titleMedium,
                textAlign: TextAlign.center,
              ),
            const SizedBox(height: 16),
            if (answered)
              FilledButton(
                onPressed: _next,
                child: Text(_isLast ? 'See score' : 'Next question'),
              ),
          ],
        ),
      ),
    );
  }
}
