import unittest
from unittest.mock import patch, MagicMock
from needledive import cactus_adapter, actions


class CoreTests(unittest.TestCase):
    def test_action_mapping(self):
        self.assertEqual(set(actions.ACTIONS), {tool["name"] for tool in cactus_adapter.TOOLS})

    def test_proposal_rejects_unknown_or_arguments(self):
        cactus = MagicMock()
        agent = cactus.Cactus.return_value.__enter__.return_value
        with patch.dict("sys.modules", {"cactus": cactus}):
            agent.complete.return_value = {"function_calls": [{"name": "unknown", "arguments": {}}]}
            self.assertIsNone(cactus_adapter.propose("test", "model.cact"))
            agent.complete.return_value = {"function_calls": [{"name": "open_calculator", "arguments": {"x": 1}}]}
            self.assertIsNone(cactus_adapter.propose("test", "model.cact"))
            agent.complete.return_value = {"function_calls": [{"name": "open_calculator", "arguments": {}}]}
            self.assertEqual(cactus_adapter.propose("test", "model.cact"), "open_calculator")


if __name__ == "__main__":
    unittest.main()
