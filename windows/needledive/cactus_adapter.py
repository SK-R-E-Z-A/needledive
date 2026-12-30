"""Cactus calls owned by the Windows version."""
import json

TOOLS = [
    {"name": "open_calculator", "description": "Open Windows Calculator.",
     "parameters": {"type": "object", "properties": {}, "additionalProperties": False}},
    {"name": "open_notepad", "description": "Open Windows Notepad.",
     "parameters": {"type": "object", "properties": {}, "additionalProperties": False}},
]


def transcribe(samples, weights):
    import cactus
    result = cactus.transcribe(samples, weights=weights)
    return result.get("text", "").strip()


def propose(text, weights):
    import cactus
    with cactus.Cactus(tools=TOOLS, weights=weights, stateless=True) as agent:
        result = agent.complete(text)
    if not result.get("success", True):
        raise ValueError(result.get("error") or "Model interpretation failed.")
    calls = result.get("function_calls") or []
    if len(calls) != 1:
        return None
    call = calls[0]
    arguments = call.get("arguments", {})
    if isinstance(arguments, str):
        arguments = json.loads(arguments)
    if call.get("name") not in {tool["name"] for tool in TOOLS} or arguments != {}:
        return None
    return call["name"]
