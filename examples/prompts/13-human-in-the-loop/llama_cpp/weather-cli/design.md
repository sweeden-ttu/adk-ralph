# System Design: human-in-the-loop

## Architecture Overview

This system provides a way for users to troubleshoot issues with the weather app. It does not solve the underlying problem, but rather helps the user work around it.

## Components

### troubleshooting-guide

**Purpose**: This component presents the actual troubleshooting steps and options. It is a static site that does not require authentication.

**File**: `public/troubleshooting.html`

## File Structure

```
human-in-the-loop/
├── public/
│   └── troubleshooting.html
└── src/
    ├── index.html
    └── main.js
```

## Technology Stack

- **Language**: javascript
- **Testing**: cargo test
- **Build Tool**: cargo

## Design Decisions

- Use JavaScript for the client-side language: JavaScript is a well-known and widely used language for web development. It provides a rich set of libraries and frameworks that can help with development and maintenance.

